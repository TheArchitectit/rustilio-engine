# RUSTILIO Engine

**Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators**

A model-agnostic inference engine in Rust, built for running large local models
on ordinary consumer hardware. One runtime owns request validation, token
selection, limits and state; the model adapter owns layout and templating;
operators and backends are interchangeable. The CPU path is the reference. The
CUDA path is opt-in and measured against it.

[![status](https://img.shields.io/badge/status-pre--alpha-yellow)](docs/architecture.md)
[![rust](https://img.shields.io/badge/Rust-1.100.1-orange)](https://www.rust-lang.org/)
[![license](https://img.shields.io/badge/license-not%20selected-lightgrey)](#license)

> Pre-alpha. Nothing here is a performance claim. Every result in this tree is
> tied to a pinned artifact, a recorded command and an evidence label.

## Why another engine

RUSTILIO reimplements observed behavior from [Strata](https://github.com/Niko1221/Strata)
and [Basalt](https://github.com/jesdga95/basalt), with
[llama.cpp](https://github.com/ggml-org/llama.cpp) and
[Ollama](https://github.com/ollama/ollama) as secondary references for device
and offload behavior. It is an engine, not a product shell: request routing and
cascades belong elsewhere, agent orchestration belongs elsewhere, and no
third-party weights ship here.

The interesting part is the contract between the pieces. A prepared model owns
its projection weights. A request owns its prefill and decode workspace. A
backend promises the same numerics the CPU reference produces, or it refuses.
That is the whole design.

## Highlights

- **One runtime, many operators.** The same generation loop drives dense
  blocks, MoE feed-forward, gated recurrence and sliding-window attention.
- **Deterministic CPU reference.** Every fixture has an independent expected
  output and an exact stop. The CPU result is the oracle the other backends are
  checked against.
- **Opt-in CUDA.** NVRTC compiles the embedded kernels at runtime through the
  CUDA Driver API. Intermediates stay on the device; token selection stays on
  the host. Explicit CUDA requests fail instead of falling back silently.
- **Evidence first.** The parity inventory, the pinned checkpoints and the
  measured cells live in the tree. A header, a filename or a quant label is not
  proof of anything.

## Quick start

Rust 1.100.1 on Linux x86-64 is the verified toolchain. The default build needs
no GPU and no CUDA libraries.

```sh
git clone https://github.com/TheArchitectit/rustilio-engine.git
cd rustilio-engine

cargo test --locked

cargo run --locked -- run cpu bigram
cargo run --locked -- run cpu residual
cargo run --locked -- run cpu contextual
```

Expected: `bigram` emits `[1, 2]`, `residual` emits `[2, 1]`, `contextual` emits
`[1]` from BOS. All three stop on EOS. The tokens are fixture integers, not
text. The contextual fixture is genuinely prefix-sensitive: `[1, 0]` produces
`[2]` and `[2, 0]` produces `[1]`.

For the full local check — formatting, both test suites, Clippy, the optimized
all-feature build and the fixture CLI:

```sh
bash scripts/check-local.sh
```

## Command line

```text
rustilio-engine run <cpu|cuda> <bigram|residual|contextual> [device-index]
rustilio-engine text cpu <model-dir> <prompt> [max-new]
rustilio-engine native-text <pack.strata> <tokenizer.json> <prompt> <max-new> <context> <kv-payload-bytes>
rustilio-engine inspect-gguf <file>
rustilio-engine plan-qwen36 <file>
rustilio-engine serve-qwen36 <complete-gguf> <tokenizer.json> [port] [context]
rustilio-engine check-cuda [device-index]
rustilio-engine compile-ptx
```

| Command | Feature | What it does |
| --- | --- | --- |
| `run cpu` | — | The three fixture models through the reference loop |
| `text cpu` | `smollm2` | Pinned SmolLM2 CPU text completion with an offline comparison |
| `native-text` | `strata-native-index`, `inkling2-tokenizer` | Bounded native text on a packed model |
| `inspect-gguf` | `gguf` | Index and tensor inspection for a real GGUF |
| `plan-qwen36` | `gguf` | The memory plan for the pinned Qwen3.6 pack |
| `serve-qwen36` | `local-chat-api` | Local Chat Completions over loopback, answer-only |
| `check-cuda` | `cuda` | Device parity against the CPU reference |
| `compile-ptx` | `cuda` | Emit Ada PTX without a GPU |

## What is verified today

- Three CPU fixture models return exact token sequences and exact stops on one
  runtime.
- A real SmolLM2 checkpoint completes text on CPU with an independent
  comparison gate.
- The pinned Qwen3.6-35B-A3B GGUF is indexed and its verified MoE slice runs
  through the projection backend.
- The Inkling-2-Mini path has verified embeddings, sliding attention, one
  complete physical layer, and the first core visit on real inputs.
- NVRTC compiles the embedded kernels to Ada PTX and `ptxas` assembles them for
  `sm_89`.

## What is not verified yet

Sustained generation, real Qwen text output, device execution parity, long
context, batching, quantized KV, multi-device placement and every performance
number. The CUDA fixture path does not run Qwen or Glimmer weights. The
alternate kernel driver work is identity reporting, not a support claim. If a
document in `docs/` says `NOT_RUN`, believe it.

## CUDA acceptance

On a Linux x86-64 host with an NVIDIA GPU and the CUDA 12.8 Update 1 NVRTC
libraries visible to the loader:

```sh
nvidia-smi
cargo run --locked --release --features cuda -- check-cuda 0
```

`check-cuda` initializes the device, JIT-compiles the embedded kernels for its
compute capability, launches work and compares against the CPU reference. It
covers a non-square projection, workspace reuse, interleaved residual
pipelines, all prepared fixtures, two multi-token prompts and exact token/stop
parity. FP32 tolerance is `abs(actual - cpu) <= 1e-5 + 1e-5 * abs(cpu)`. Only
the final `CUDA parity PASS` line with exit status 0 satisfies the gate.

To reproduce the compile-only path without a GPU:

```sh
cargo run --locked --features cuda -- compile-ptx > /tmp/rustilio-fp32-sm89.ptx
ptxas -arch=sm_89 /tmp/rustilio-fp32-sm89.ptx -o /tmp/rustilio-fp32-sm89.cubin
```

## Architecture

The engine keeps one Rust runtime for request validation, token selection,
limits and eventually scheduling. Tensor layout, templating and graph-specific
state live in the model adapter. Operators and backend contracts are shared
rather than cloned. CPU numerical proof precedes targeted device correctness;
real device correctness precedes performance work.

Read [docs/architecture.md](docs/architecture.md) for the placement model and
the exclusions. The pinned Strata behavior inventory is
[docs/parity/strata-v0.2.38.md](docs/parity/strata-v0.2.38.md).

## Roadmap

The work is planned as evidence-gated stages: baseline and gate integrity,
artifact identity, graph state, text and request contracts, matched
benchmarks, resource accounting, packed operators, residency policy, device
qualification, accelerated inference and release readiness. Each stage has an
exit gate and a stop condition.

Start at [openspec/changes/local-inference-2026/sprint-plan.md](openspec/changes/local-inference-2026/sprint-plan.md).

## Contributing

Read [openspec/COLLABORATION.md](openspec/COLLABORATION.md) first. It explains
how to claim a work set, what an agent records in
[openspec/claims/](openspec/claims/README.md), and how several people can work
in parallel without colliding.

```sh
python3 scripts/claims-status.py
bash scripts/claim-set.sh P0.1b --agent <session-id> --operator <login>
```

Small, honest pull requests with a recorded command and an evidence label beat
large ones. Do not commit weights, credentials or infrastructure names.

## References

| Project | Role here |
| --- | --- |
| [Strata](https://github.com/Niko1221/Strata) | Product behavior parity target |
| [Basalt](https://github.com/jesdga95/basalt) | Secondary model-execution and drafting reference |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | Secondary device and offload reference |
| [Ollama](https://github.com/ollama/ollama) | Secondary GPU and offload reference |

None of these is a dependency. Their supported hardware and features do not
carry over to RUSTILIO.

## License

No project license has been selected yet. See
[docs/architecture.md](docs/architecture.md) for the standing decision and the
third-party terms that must stay separate.
