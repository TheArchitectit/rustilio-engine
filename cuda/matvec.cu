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
// One thread owns one output row; the activation quant is computed on the host.
extern "C" __global__ void matvec_q6k_q8k(
    float *output, const unsigned char *weights, const signed char *input_q8,
    const float *input_scales, unsigned int rows, unsigned int cols) {
    const unsigned int row = blockIdx.x * blockDim.x + threadIdx.x;
    if (row >= rows) return;
    const unsigned int blocks = cols >> 8;
    const unsigned int row_bytes = blocks * 210;
    float total = 0.0f;
#pragma unroll 2
    for (unsigned int b = 0; b < blocks; ++b) {
        const unsigned char *block =
            weights + (unsigned long long)row * row_bytes + b * 210;
        const signed char *scales = (const signed char *)(block + 192);
        int sums[16];
#pragma unroll
        for (int g = 0; g < 16; ++g) sums[g] = 0;
#pragma unroll
        for (int half = 0; half < 2; ++half) {
            const unsigned char *ql = block + half * 64;
            const unsigned char *qh = block + 128 + half * 32;
            const int base = half * 128;
#pragma unroll
            for (int l = 0; l < 32; ++l) {
                const int low = ql[l];
                const int high = ql[l + 32];
                const int bits = qh[l];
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
            (unsigned short)(block[208] | (block[209] << 8));
        const float d = half_to_float(raw) * input_scales[b];
        float sum = 0.0f;
#pragma unroll
        for (int g = 0; g < 16; ++g) sum += d * (float)scales[g] * (float)sums[g];
        total += sum;
    }
    output[row] = total;
}
