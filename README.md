# RUSTILIO Engine
Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.

This independent starter runs three tiny, original token models through one Rust generation loop. The CPU backend is the reference. The optional CUDA backend launches an original row-major FP32 matrix-vector kernel using NVIDIA NVRTC and the CUDA Driver API through `cudarc`. The CLI prepares model projections once and uses an independent prefill/decode session per request. The CUDA path keeps FP32 projection weights on the device while a prepared model lives; its input vectors and outputs still move between host and device for each projection. This is not a working Qwen or Glimmer inference engine.

## Run it

Rust `1.100.1` on Linux x86-64 was used for verification. The default CPU build needs no CUDA libraries or GPU.

```sh
cargo test --locked
cargo run --locked -- run cpu bigram
cargo run --locked -- run cpu residual
cargo run --locked -- run cpu contextual
```

Expected fixture results: `bigram` produces `[1, 2]`, `residual` produces `[2, 1]`, and `contextual` produces `[1]` from BOS. All stop on EOS. Tokens are fixture integers, not text. The contextual fixture is genuinely prefix-sensitive: `[1, 0]` generates `[2]`, while `[2, 0]` generates `[1]`. These three different models use one runtime and backend contract.

## CUDA acceptance on NVIDIA hardware

Use a Linux x86-64 host with an NVIDIA GPU and the CUDA 12.8 Update 1 NVRTC libraries visible to its loader. Use an installed driver that meets the [NVIDIA CUDA 12.8 Update 1 toolkit driver requirement](https://docs.nvidia.com/cuda/archive/12.8.1/cuda-toolkit-release-notes/index.html); the runtime JIT needs support for the emitted PTX ISA. Avoid Toolkit stub driver libraries. No installation, service restart, or workload unload is needed if the prerequisites and available GPU capacity are already in place.

```sh
nvidia-smi
cargo run --locked --release --features cuda -- check-cuda 0
```

`0` is the first visible CUDA device. The command initializes the device, compiles the embedded kernel for its compute capability, loads it, launches work, and checks GPU results against the CPU reference. It checks a 257×17 non-square projection, reuses one uploaded matrix for three dispatches with two distinct inputs, then checks all four input tokens of all prepared fixtures, two multi-token contextual prompts, and exact token/stop parity. FP32 numerical checks use `abs(actual - cpu) <= 1e-5 + 1e-5 * abs(cpu)`. Only the final `CUDA parity PASS` line and zero exit status satisfy this gate. Explicit CUDA requests fail rather than silently switching to CPU.

### Verified without a GPU

- All three CPU fixture commands return the expected token sequences.
- CPU-only and CUDA-enabled tests, formatting, and Clippy passed.
- NVIDIA NVRTC 12.8 compiled the exact embedded CUDA source to Ada PTX 8.7. NVIDIA `ptxas` 12.8.93 assembled it for `sm_89` into a CUDA binary. This proves compilation and assembly, not device execution.
- CPU-only, missing-driver, and missing-NVRTC negative paths exited with status 1 and a diagnostic. Driver JIT, GPU launch, numerical parity and performance are **not yet verified**.

To reproduce the NVRTC-only compilation when NVRTC is available, including on a machine without a GPU:

```sh
cargo run --locked --features cuda -- compile-ptx > /tmp/inference-matvec-sm89.ptx
ptxas -arch=sm_89 /tmp/inference-matvec-sm89.ptx -o /tmp/inference-matvec-sm89.cubin
```

See [architecture and exclusions](docs/architecture.md) and the [next Claude Code pass](docs/claude-code.md).
