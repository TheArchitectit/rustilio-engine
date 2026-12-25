# RUSTILIO Engine
Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.

RUSTILIO is an independent Rust inference engine built by reverse-engineering and testing behavior from Strata and Basalt, with llama.cpp and Ollama as additional references, including their Vulkan GPU backend work. Strata is the product parity target; the other projects inform the design and help cross-check behavior.

The goal is ultra-efficient local inference for large models on lower-end consumer hardware: advanced tiering across GPU memory, system RAM and SSD, read-ahead, offload, and splitting model work across multiple devices. These are roadmap goals, not shipped features or measured speed claims. Current parity evidence is limited to specific scalar CPU paths on pinned models and inputs. See the [architecture and roadmap](docs/architecture.md) and the [pinned Strata parity inventory](docs/parity/strata-v0.2.38.md).

RUSTILIO focuses on the inference engine. It decides where model data and computation go within a run. Request routing and model cascades belong to rad-gateway; agent orchestration belongs to RADICAL.

Three small, original token fixtures run through one Rust generation loop. The CPU backend is the reference. The optional CUDA backend uses NVIDIA NVRTC and the CUDA Driver API through `cudarc` to run row-major FP32 matrix-vector, ReLU and original-input skip-add kernels. A prepared model owns its projection weights, and each request owns a prefill/decode workspace. On CUDA, the prepared path uploads one input and reads one logits vector per evaluation; intermediate activation values stay on the device. The runtime still selects tokens on the host. This CUDA fixture path does not run Qwen or Glimmer weights.

## Run it

Rust `1.100.1` on Linux x86-64 was used for verification. The default CPU build needs no CUDA libraries or GPU.

```sh
cargo test --locked
cargo run --locked -- run cpu bigram
cargo run --locked -- run cpu residual
cargo run --locked -- run cpu contextual
```

Run `bash scripts/check-local.sh` for formatting, both test suites, Clippy, the optimized all-feature build, and the CPU fixture CLI checks in one command.

Expected fixture results: `bigram` produces `[1, 2]`, `residual` produces `[2, 1]`, and `contextual` produces `[1]` from BOS. All stop on EOS. Tokens are fixture integers, not text. The contextual fixture is genuinely prefix-sensitive: `[1, 0]` generates `[2]`, while `[2, 0]` generates `[1]`. These three different models use one runtime and backend contract.

## CUDA acceptance on NVIDIA hardware

Use a Linux x86-64 host with an NVIDIA GPU and the CUDA 12.8 Update 1 NVRTC libraries visible to its loader. Use an installed driver that meets the [NVIDIA CUDA 12.8 Update 1 toolkit driver requirement](https://docs.nvidia.com/cuda/archive/12.8.1/cuda-toolkit-release-notes/index.html); the runtime JIT needs support for the emitted PTX ISA. Avoid Toolkit stub driver libraries. No installation, service restart, or workload unload is needed if the prerequisites and available GPU capacity are already in place.

```sh
nvidia-smi
cargo run --locked --release --features cuda -- check-cuda 0
```

`0` is the first visible CUDA device. The command initializes the device, compiles the embedded kernel for its compute capability, loads it, launches work, and checks GPU results against the CPU reference. It checks a 257×17 non-square projection, reuses one uploaded matrix for three dispatches with two distinct inputs, then checks two interleaved workspaces on a 257-wide residual pipeline against independent expected values. Finally it checks all four input tokens of all prepared fixtures, two multi-token contextual prompts, and exact token/stop parity. FP32 numerical checks use `abs(actual - cpu) <= 1e-5 + 1e-5 * abs(cpu)`. Only the final `CUDA parity PASS` line and zero exit status satisfy this gate. Explicit CUDA requests fail rather than silently switching to CPU.

### Alternate kernel drivers (research)

The CUDA userspace is the same under NVIDIA's proprietary kernel module and
under nvdriver, the clean-room Rust Linux kernel driver, so there is no second
backend to select. `src/driver.rs` reports which kernel driver it observed and
`RUSTILIO_CUDA_DRIVER=proprietary|nvdriver` fails closed on a mismatch. No
nvdriver run exists on any device, and Pascal support upstream is branch-scoped.
See [the alternate-driver research](docs/research/alternate-driver-support/README.md);
this is identity reporting, not a support claim.

### Verified without a GPU

- All three CPU fixture commands return the expected token sequences.
- Drop 05 passed 22 default-feature tests and 26 all-feature tests. The opt-in SmolLM2 and Qwen3.6 evidence gates are separate. Formatting, Clippy and the optimized all-feature build passed.
- In Drop 03, NVIDIA NVRTC 12.8 compiled the exact embedded matvec, ReLU and add-input kernels to Ada PTX 8.7. NVIDIA `ptxas` 12.8.93 assembled it for `sm_89` into a CUDA binary. The CUDA source is unchanged in Drops 04 and 05. This proves compilation and assembly, not device execution.
- The CPU-only and missing-driver negative paths exited with status 1 and a diagnostic. Driver JIT, GPU launch, numerical parity and performance are **not yet verified**.

To reproduce the NVRTC-only compilation when NVRTC is available, including on a machine without a GPU:

```sh
cargo run --locked --features cuda -- compile-ptx > /tmp/rustilio-fp32-sm89.ptx
ptxas -arch=sm_89 /tmp/rustilio-fp32-sm89.ptx -o /tmp/rustilio-fp32-sm89.cubin
```

See [architecture and exclusions](docs/architecture.md) and the [next Claude Code pass](docs/claude-code.md), and the [OpenSpec change](openspec/changes/session-resident-activations/proposal.md).

## Real checkpoint and parity work

Run the optional `smollm2` feature for [pinned SmolLM2 CPU text completion](docs/smollm2.md), with an offline independent comparison. This does not add a Strata model or a CUDA model path. The [pinned v0.2.38 parity inventory](docs/parity/strata-v0.2.38.md) tracks full product scope and acceptance evidence.

## First Strata-family slice

The optional `gguf` feature can inspect the pinned Qwen3.6-35B-A3B GGUF and run its verified MoE feed-forward slice through the existing projection backend. Follow the [Qwen3.6 proof and format limits](docs/qwen36-gguf.md). This does not yet generate Qwen3.6 text or verify a full model.
