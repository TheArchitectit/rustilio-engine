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
