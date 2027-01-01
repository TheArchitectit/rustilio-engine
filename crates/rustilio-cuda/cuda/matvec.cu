// Row-major FP32 matrix-vector product. One thread owns one output row.
extern "C" __global__ void matvec_f32(
    float *output, const float *weights, const float *input,
    unsigned int rows, unsigned int cols) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    if (row >= rows) return;
    const unsigned long long base = (unsigned long long)row * cols;
    float accum = 0.0f;
    for (unsigned int col = 0; col < cols; ++col) {
        accum += weights[base + col] * input[col];
    }
    output[row] = accum;
}

// These pointwise steps operate only on the current activation buffer.
extern "C" __global__ void relu_f32(float *values, unsigned int count) {
    const unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < count) values[i] = fmaxf(values[i], 0.0f);
}

extern "C" __global__ void add_input_f32(
    float *values, const float *original, unsigned int count) {
    const unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < count) values[i] += original[i];
}

// IEEE half decode without the NVRTC half headers, so the kernel source keeps
// compiling on every pinned toolkit.
static __device__ float half_to_float(unsigned short h) {
    const unsigned int sign = h >> 15;
    const unsigned int exponent = (h >> 10) & 0x1f;
    const unsigned int mantissa = h & 0x3ff;
    float value;
    if (exponent == 0) {
        value = (float)mantissa * (1.0f / 16777216.0f);
    } else if (exponent == 31) {
        value = mantissa == 0 ? (1.0f / 0.0f) : (0.0f / 0.0f);
    } else {
        value = (1.0f + (float)mantissa * (1.0f / 1024.0f)) *
                exp2f((float)exponent - 15.0f);
    }
    return sign ? -value : value;
}

// Q6_K weights resident in device memory dotted with Q8_K activations, the
// llama.cpp super-block layout (256 values: ql[128] qh[64] scales[16] d).
// One thread owns one (slice, row) partial; the activation quant is computed
// on the host and `reduce_q6k_partials` finishes the row in slice order.
extern "C" __global__ void matvec_q6k_q8k(
    float *partials, const unsigned char *weights, const signed char *input_q8,
    const float *input_scales, unsigned int rows, unsigned int cols,
    unsigned int chunks) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    if (row >= rows) return;
    const unsigned int blocks = cols >> 8;
    // grid.y slices the super-block range so a projection with few rows still
    // keeps the device busy; each slice stores one partial and the ordered
    // reduction sums them, so identical runs stay bitwise identical.
    const unsigned int first = blockIdx.y * blocks / chunks;
    const unsigned int last = (blockIdx.y + 1) * blocks / chunks;
    float *slot = partials + (unsigned long long)blockIdx.y * rows + row;
    if (first >= last) {
        *slot = 0.0f;
        return;
    }
    // Layout: (super-block, byte within the 210, row), so a warp's reads of
    // one byte of one super-block are consecutive.
    const unsigned long long rows_per_byte = rows;
    float total = 0.0f;
    for (unsigned int b = first; b < last; ++b) {
        const unsigned char *block =
            weights + ((unsigned long long)b * 210) * rows_per_byte + row;
        const signed char *scales = (const signed char *)(block + 192 * rows_per_byte);
        int sums[16];
#pragma unroll
        for (int g = 0; g < 16; ++g) sums[g] = 0;
#pragma unroll
        for (int half = 0; half < 2; ++half) {
            const unsigned char *ql = block + (half * 64) * rows_per_byte;
            const unsigned char *qh = block + (128 + half * 32) * rows_per_byte;
            const int base = half * 128;
#pragma unroll
            for (int l = 0; l < 32; ++l) {
                const int low = ql[(unsigned long long)l * rows_per_byte];
                const int high = ql[(unsigned long long)(l + 32) * rows_per_byte];
                const int bits = qh[(unsigned long long)l * rows_per_byte];
                int i = base + l;
                sums[i >> 4] += (((low & 0x0f) | ((bits & 3) << 4)) - 32) *
                                (int)input_q8[b * 256 + i];
                i = base + l + 32;
                sums[i >> 4] += (((high & 0x0f) | (((bits >> 2) & 3) << 4)) - 32) *
                                (int)input_q8[b * 256 + i];
                i = base + l + 64;
                sums[i >> 4] += (((low >> 4) | (((bits >> 4) & 3) << 4)) - 32) *
                                (int)input_q8[b * 256 + i];
                i = base + l + 96;
                sums[i >> 4] += (((high >> 4) | (((bits >> 6) & 3) << 4)) - 32) *
                                (int)input_q8[b * 256 + i];
            }
        }
        const unsigned short raw =
            (unsigned short)(block[208 * rows_per_byte] | (block[209 * rows_per_byte] << 8));
        const float d = half_to_float(raw) * input_scales[b];
        float sum = 0.0f;
#pragma unroll
        for (int g = 0; g < 16; ++g)
            sum += d * (float)scales[(unsigned long long)g * rows_per_byte] *
                   (float)sums[g];
        total += sum;
    }
    *slot = total;
}

// Q4_K weights resident in device memory dotted with Q8_K activations, the
// llama.cpp super-block layout (256 values: d, dmin, 12 scale/min bytes,
// 128 quant bytes). One thread owns one (slice, row) partial, in the same
// arithmetic as the host reference `ggml_vec_dot_q4_K_q8_K`:
// `d*dy*(sc*sum(q*qy) - m*sum(qy))` per 32-value sub-block with integer sums,
// so the row is compared with the same operator the host leg keeps.
static __device__ void q4k_scale_min(
    const unsigned char *scales, unsigned long long rpb, int j, int *sc, int *m) {
    if (j < 4) {
        *sc = scales[(unsigned long long)j * rpb] & 63;
        *m = scales[(unsigned long long)(j + 4) * rpb] & 63;
    } else {
        *sc = (scales[(unsigned long long)(j + 4) * rpb] & 0x0f) |
              ((scales[(unsigned long long)(j - 4) * rpb] >> 6) << 4);
        *m = (scales[(unsigned long long)(j + 4) * rpb] >> 4) |
             ((scales[(unsigned long long)j * rpb] >> 6) << 4);
    }
}

extern "C" __global__ void matvec_q4k_q8k(
    float *partials, const unsigned char *weights, const signed char *input_q8,
    const float *input_scales, unsigned int rows, unsigned int cols,
    unsigned int chunks) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    if (row >= rows) return;
    const unsigned int blocks = cols >> 8;
    const unsigned int first = blockIdx.y * blocks / chunks;
    const unsigned int last = (blockIdx.y + 1) * blocks / chunks;
    float *slot = partials + (unsigned long long)blockIdx.y * rows + row;
    if (first >= last) {
        *slot = 0.0f;
        return;
    }
    const unsigned long long rows_per_byte = rows;
    float total = 0.0f;
    for (unsigned int b = first; b < last; ++b) {
        const unsigned char *block = weights + ((unsigned long long)b * 144) * rows_per_byte + row;
        const unsigned short raw_d =
            (unsigned short)(block[0] | (block[1 * rows_per_byte] << 8));
        const unsigned short raw_min =
            (unsigned short)(block[2 * rows_per_byte] | (block[3 * rows_per_byte] << 8));
        const float d = half_to_float(raw_d);
        const float dmin = half_to_float(raw_min);
        const float dy = input_scales[b];
        const unsigned char *scales = block + 4 * rows_per_byte;
        float sum = 0.0f;
#pragma unroll
        for (int g = 0; g < 4; ++g) {
            int sumi_lo = 0, sumy_lo = 0, sumi_hi = 0, sumy_hi = 0;
#pragma unroll
            for (int l = 0; l < 32; ++l) {
                const int code = block[((unsigned long long)(16 + g * 32 + l)) * rows_per_byte];
                const int lo = input_q8[b * 256 + g * 64 + l];
                const int hi = input_q8[b * 256 + g * 64 + 32 + l];
                sumi_lo += (code & 0x0f) * lo;
                sumy_lo += lo;
                sumi_hi += (code >> 4) * hi;
                sumy_hi += hi;
            }
            int sc = 0, m = 0;
            q4k_scale_min(scales, rows_per_byte, 2 * g, &sc, &m);
            sum += d * dy * (float)(sc * sumi_lo) - dmin * dy * (float)(m * sumy_lo);
            q4k_scale_min(scales, rows_per_byte, 2 * g + 1, &sc, &m);
            sum += d * dy * (float)(sc * sumi_hi) - dmin * dy * (float)(m * sumy_hi);
        }
        total += sum;
    }
    *slot = total;
}

// Batched FP32 matrix-vector product: one launch applies the same row-major
// weights to `batch` input vectors. One thread owns one (batch, row) output.
extern "C" __global__ void matvec_f32_batch(
    float *output, const float *weights, const float *inputs,
    unsigned int rows, unsigned int cols, unsigned int batch) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned int b = blockIdx.y;
    if (row >= rows || b >= batch) return;
    const unsigned long long wbase = (unsigned long long)row * cols;
    const unsigned long long ibase = (unsigned long long)b * cols;
    float accum = 0.0f;
    for (unsigned int col = 0; col < cols; ++col) {
        accum += weights[wbase + col] * inputs[ibase + col];
    }
    output[(unsigned long long)b * rows + row] = accum;
}

// Batched form of matvec_q6k_q8k: the packed weights upload once, grid.z picks
// the prompt position and the per-position Q8_K activation planes are packed
// back to back, so prefill launches once per weight tile. Each (position,
// slice, row) partial lands in its own slot for the ordered reduction.
extern "C" __global__ void matvec_q6k_q8k_batch(
    float *partials, const unsigned char *weights, const signed char *input_q8,
    const float *input_scales, unsigned int rows, unsigned int cols,
    unsigned int chunks, unsigned int batch) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned int b = blockIdx.z;
    if (row >= rows || b >= batch) return;
    const unsigned int blocks = cols >> 8;
    const unsigned int first = blockIdx.y * blocks / chunks;
    const unsigned int last = (blockIdx.y + 1) * blocks / chunks;
    float *slot =
        partials + ((unsigned long long)b * chunks + blockIdx.y) * rows + row;
    if (first >= last) {
        *slot = 0.0f;
        return;
    }
    input_q8 += (unsigned long long)b * cols;
    input_scales += (unsigned long long)b * blocks;
    const unsigned long long rows_per_byte = rows;
    float total = 0.0f;
    for (unsigned int blk = first; blk < last; ++blk) {
        const unsigned char *block =
            weights + ((unsigned long long)blk * 210) * rows_per_byte + row;
        const signed char *scales = (const signed char *)(block + 192 * rows_per_byte);
        int sums[16];
#pragma unroll
        for (int g = 0; g < 16; ++g) sums[g] = 0;
#pragma unroll
        for (int half = 0; half < 2; ++half) {
            const unsigned char *ql = block + (half * 64) * rows_per_byte;
            const unsigned char *qh = block + (128 + half * 32) * rows_per_byte;
            const int base = half * 128;
#pragma unroll
            for (int l = 0; l < 32; ++l) {
                const int low = ql[(unsigned long long)l * rows_per_byte];
                const int high = ql[(unsigned long long)(l + 32) * rows_per_byte];
                const int bits = qh[(unsigned long long)l * rows_per_byte];
                int i = base + l;
                sums[i >> 4] += (((low & 0x0f) | ((bits & 3) << 4)) - 32) *
                                (int)input_q8[blk * 256 + i];
                i = base + l + 32;
                sums[i >> 4] += (((high & 0x0f) | (((bits >> 2) & 3) << 4)) - 32) *
                                (int)input_q8[blk * 256 + i];
                i = base + l + 64;
                sums[i >> 4] += (((low >> 4) | (((bits >> 4) & 3) << 4)) - 32) *
                                (int)input_q8[blk * 256 + i];
                i = base + l + 96;
                sums[i >> 4] += (((high >> 4) | (((bits >> 6) & 3) << 4)) - 32) *
                                (int)input_q8[blk * 256 + i];
            }
        }
        const unsigned short raw =
            (unsigned short)(block[208 * rows_per_byte] | (block[209 * rows_per_byte] << 8));
        const float d = half_to_float(raw) * input_scales[blk];
        float sum = 0.0f;
#pragma unroll
        for (int g = 0; g < 16; ++g)
            sum += d * (float)scales[(unsigned long long)g * rows_per_byte] *
                   (float)sums[g];
        total += sum;
    }
    *slot = total;
}

// Ordered second stage of the split Q6_K reduction: one thread owns one
// (position, row) output and adds the slice partials in ascending slice
// order. The order is fixed, so identical runs are bitwise identical.
extern "C" __global__ void reduce_q6k_partials(
    float *output, const float *partials, unsigned int rows, unsigned int chunks,
    unsigned int batch) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned int b = blockIdx.y;
    if (row >= rows || b >= batch) return;
    const unsigned long long base =
        ((unsigned long long)b * chunks) * rows + row;
    float total = 0.0f;
    for (unsigned int slice = 0; slice < chunks; ++slice)
        total += partials[base + (unsigned long long)slice * rows];
    output[(unsigned long long)b * rows + row] = total;
}

// Fused Q6_K x Q8_K projection and ordered slice reduction in one launch.
// One block covers 32 rows and `chunks` slices (threadIdx.y). The per-slice
// arithmetic and the slice order match matvec_q6k_q8k + reduce_q6k_partials,
// so the result is bitwise identical while the partial buffer and the second
// launch disappear.
extern "C" __global__ void matvec_q6k_q8k_fused(
    float *output, const unsigned char *weights, const signed char *input_q8,
    const float *input_scales, unsigned int rows, unsigned int cols,
    unsigned int chunks, unsigned int batch) {
    const unsigned int row = blockIdx.x * 32 + threadIdx.x;
    const unsigned int slice = threadIdx.y;
    const unsigned int position = blockIdx.y;
    const unsigned int blocks = cols >> 8;
    __shared__ float partial[32 * 32];
    float total = 0.0f;
    if (row < rows && position < batch && slice < chunks) {
        const unsigned int first = slice * blocks / chunks;
        const unsigned int last = (slice + 1) * blocks / chunks;
        const unsigned long long rows_per_byte = rows;
        input_q8 += (unsigned long long)position * cols;
        input_scales += (unsigned long long)position * blocks;
        for (unsigned int b = first; b < last; ++b) {
            const unsigned char *block =
                weights + ((unsigned long long)b * 210) * rows_per_byte + row;
            const signed char *scales = (const signed char *)(block + 192 * rows_per_byte);
            int sums[16];
#pragma unroll
            for (int g = 0; g < 16; ++g) sums[g] = 0;
#pragma unroll
            for (int half = 0; half < 2; ++half) {
                const unsigned char *ql = block + (half * 64) * rows_per_byte;
                const unsigned char *qh = block + (128 + half * 32) * rows_per_byte;
                const int base = half * 128;
#pragma unroll
                for (int l = 0; l < 32; ++l) {
                    const int low = ql[(unsigned long long)l * rows_per_byte];
                    const int high = ql[(unsigned long long)(l + 32) * rows_per_byte];
                    const int bits = qh[(unsigned long long)l * rows_per_byte];
                    int i = base + l;
                    sums[i >> 4] += (((low & 0x0f) | ((bits & 3) << 4)) - 32) *
                                    (int)input_q8[b * 256 + i];
                    i = base + l + 32;
                    sums[i >> 4] += (((high & 0x0f) | (((bits >> 2) & 3) << 4)) - 32) *
                                    (int)input_q8[b * 256 + i];
                    i = base + l + 64;
                    sums[i >> 4] += (((low >> 4) | (((bits >> 4) & 3) << 4)) - 32) *
                                    (int)input_q8[b * 256 + i];
                    i = base + l + 96;
                    sums[i >> 4] += (((high >> 4) | (((bits >> 6) & 3) << 4)) - 32) *
                                    (int)input_q8[b * 256 + i];
                }
            }
            const unsigned short raw =
                (unsigned short)(block[208 * rows_per_byte] | (block[209 * rows_per_byte] << 8));
            const float d = half_to_float(raw) * input_scales[b];
            float sum = 0.0f;
#pragma unroll
            for (int g = 0; g < 16; ++g)
                sum += d * (float)scales[(unsigned long long)g * rows_per_byte] *
                       (float)sums[g];
            total += sum;
        }
    }
    partial[slice * 32 + threadIdx.x] = total;
    __syncthreads();
    if (threadIdx.y == 0 && row < rows && position < batch) {
        float sum = 0.0f;
        for (unsigned int s = 0; s < chunks; ++s)
            sum += partial[s * 32 + threadIdx.x];
        output[(unsigned long long)position * rows + row] = sum;
    }
}
