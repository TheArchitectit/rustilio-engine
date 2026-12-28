<p align="center">
  <img src="docs/assets/banner.svg" alt="RUSTILIO: a local LLM inference engine written in Rust, built to run models a different way" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-BSD--3--Clause-2b2d30" alt="License: BSD-3-Clause"></a>
  <img src="https://img.shields.io/badge/written%20in-Rust-b4531f" alt="Written in Rust">
  <a href="https://github.com/TheArchitectit/rustilio-engine/tags"><img src="https://img.shields.io/badge/status-alpha-6d6f73" alt="Status: alpha"></a>
  <a href="https://github.com/sponsors/TheArchitectit"><img src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-b4531f" alt="Sponsor on GitHub"></a>
</p>

<p align="center">
  <a href="#why-rustilio">Why</a> ·
  <a href="#where-it-is-today">Status</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#sponsor">Sponsor</a>
</p>

# RUSTILIO Engine

**Our own inference engine, built to run models larger than your graphics card on hardware you already have.**

*Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.*

A big model does not have to live entirely on the GPU. RUSTILIO's aim is to treat GPU memory, system RAM and SSD as one hierarchy, and to decide what belongs where. Inference runs on the GPU with open GGUF weights. RAM and SSD hold what is waiting its turn.

The project is young and moving fast: first commit on December 22, 2026, and by December 28 it had more than 600 commits, over 30 alpha tags and its **first chat response served through CUDA**.

## Why RUSTILIO

Take one target model, Qwen4-35B-A3B: a single 38.58 GB file. It does not fit in 16 GiB. Keeping attention on the GPU and streaming the experts helps, but the file also holds a 14.08 GB per-layer embedding table read in 88-byte rows, while memory moves in 4 KiB pages. The spine, the expert banks and the narrow row reads each need their own budget.

That planner is what we are building toward. The point is not to outrun another engine or to copy one. It is to run things differently, and to start with the part that has to be right first: how the engine reads and keeps model data, and whether what comes out is correct.

- **Our own code and design.** A Rust engine with its own cache layer, pack verification, file I/O, text streaming, command line and local chat API.
- **Checked against references.** Model paths are compared with independent implementations before we build on them.
- **Built in the open with coding agents.** Writer and reviewer sessions are separate, work is specified before it is built, and gates that cannot run say so.

## Where it is today

RUSTILIO is **alpha**. It is an engine under construction, not yet a general model runner, and it makes no speed or fit claims.

| Capability | Where it stands |
| --- | --- |
| **CUDA chat serving** | First response recorded: Qwen3.8 2B Q6_K, one bounded `/v1/chat/completions` request on a single-GPU test guest. Matrix-vector products run on the card; other operators still run on the CPU. Output parity and timing are not yet measured. |
| **CUDA kernels** | Test fixtures match the CPU reference, including on a 4 GiB RTX 3050 Ti laptop GPU ([record](docs/qa/2026-12-27-ga107m-early-cell.md)). |
| **Local chat APIs** | OpenAI-style and Anthropic-style loopback endpoints for pinned Qwen3.6 ranges, exercised with official SDKs on the CPU test path ([SDK gate](docs/qwen36-local-sdk.md), [Messages](docs/qwen36-local-anthropic.md)). |
| **Text generation** | One-shot and streamed generation from a file-backed model pack on the CPU test path. |
| **Model checks** | SmolLM2 135M matched token by token against an independent FP32 reference. Selected Inkling-2-Mini cases match [Strata v0.2.38](https://github.com/Niko1221/Strata/releases/tag/v0.2.38). |
| **GPU / RAM / SSD placement** | The goal. Not built yet. |

The CPU path is for testing only: fixtures, prototypes and an independent reference. It is never a product mode or a fallback.

## How a request flows

<p align="center">
  <img src="docs/assets/architecture.svg" alt="Request flow: chat template and tokenizer, runtime loop, model adapter and backend contract, CUDA on the GPU plus host CPU operators. Tiered GPU, RAM and SSD placement is planned." width="100%">
</p>

One request loop and one backend contract are shared by every model adapter. If you ask for CUDA and it fails, the request stops. It never quietly drops to CPU. The [architecture notes](docs/architecture.md) follow a request through the code.

## Quickstart

Linux x86-64. Start with a smoke test: three tiny fixtures, no GPU and no model download. Builds go through a wrapper that checks for the current stable Rust (via `rustup`) and a clean clone of the [nvdriver](https://github.com/nvdriver/nvdriver) source. It only reads that source; nothing is installed or loaded. Details are in [Before every rebuild](CONTRIBUTING.md#before-every-rebuild).

```sh
git clone https://github.com/TheArchitectit/rustilio-engine.git
git clone https://github.com/nvdriver/nvdriver.git nvdriver-src
export NVDRIVER_SOURCE="$PWD/nvdriver-src"
cd rustilio-engine

python3 -B scripts/rebuild.py -- cargo test --locked

python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu bigram
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu residual
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu contextual
```

Expected output from the three runs (integers, not text):

```text
backend=cpu model=bigram tokens=[1, 2] stop=Eos
backend=cpu model=residual tokens=[2, 1] stop=Eos
backend=cpu model=contextual tokens=[1] stop=Eos
```

### On an NVIDIA GPU

With the CUDA toolkit installed:

```sh
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda -- check-cuda
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda -- run cuda bigram
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda,gguf,local-chat-api -- \
  serve-qwen35 /path/to/Qwen3.8-2B-Q6_K.gguf /path/to/tokenizer.json 8080 128
```

`serve-qwen35` accepts one pinned model file and tokenizer, with a context of up to 1024. You supply them; no weights ship with this repository. The [Arch and CachyOS guide](docs/INSTALL-ARCH.md) lists their checksums and a sample request. The server binds `127.0.0.1` only and has no authentication, so do not proxy it.

More paths: [SmolLM2](docs/smollm2.md), [Qwen3.6 GGUF](docs/qwen36-gguf.md) and the [native `.strata` reference](docs/inkling2-native-index.md).

## Roadmap

| Phase | What it delivers | Stage |
| --- | --- | --- |
| **P1 · Verified model core** | Whole-model identity, checked adapters, immutable weights with per-request state | Planned work, first adapters in place |
| **P2 · Local serving** | Templates, stops, reasoning and tools, overlapping sessions, cancellation, and authenticated access beyond loopback | Loopback chat works; the rest is ahead |
| **P3 · Measurement and admission** | Quality and speed benchmarks, explicit GPU/RAM/SSD budgets, rejecting over-budget loads before allocating | Ahead |
| **P4 · Packed and tiered execution** | Quantized operators, then GPU/RAM/SSD residency and read-ahead | Packed operators landed and CPU-tested; not yet run on a real pack |
| **P5 · Qualified GPU inference** | Output parity and measured qualification on a real model | First CUDA response recorded; qualification ahead |
| **P6 · Daily use** | A measured Qwen4 release, then more models, vision and multi-GPU | Ahead |

The full dependency-ordered plan is in the [local inference sprint plan](openspec/changes/local-inference-2026/sprint-plan.md). Possible later models are listed as [candidates](docs/MODEL-CANDIDATES.md), with no support claim.

## Sponsor

RUSTILIO is independent and open source. The road ahead is the hard and interesting part: GPU parity on a real model, then tiered memory that lets bigger models run on smaller cards. If you want to see that happen, sponsorship supports the continued work.

- [GitHub Sponsors](https://github.com/sponsors/TheArchitectit)
- [Buy Me a Coffee](https://www.buymeacoffee.com/TheArchitectit)

A star or a test report helps too.

## Contributing

Good first contributions:

- Run `python3 -B scripts/rebuild.py -- bash scripts/check-local.sh` and report your toolchain and the exact output, pass or fail.
- Take one bounded evidence check from `scripts/` and record the result.
- Find a sentence in the docs that claims more than its evidence and fix it.

Start with the [contributing guide](CONTRIBUTING.md), the [agent handoff](docs/HANDOFF.md) and the [documentation index](docs/README.md).

### How the work is run

Changes are written as [OpenSpec](https://github.com/Fission-AI/OpenSpec) packages before they are built. The [Agent Guardrails Template](https://github.com/TheArchitectit/agent-guardrails-template) supplies the working rules for agent-written code, and the [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework) supplies the gates. Enforcement is not complete yet: CI is wired but does not currently pass, so results are checked locally. A [topology hygiene gate](docs/TOPOLOGY-HYGIENE.md) keeps infrastructure names out of commits.

Work happens on `work/` branches and lands on `main` after checks; see the [collaboration guide](openspec/COLLABORATION.md). The old `scripts/nvdriver/` harnesses are inert stubs. Never run the alpha.18 copies, which probe the host and GPU even in a dry run ([why](docs/ALPHA.md#historical-harness-safety)).

## Credits

- [Strata](https://github.com/Niko1221/Strata), by Niko1221 and the Strata contributors ([MIT](https://github.com/Niko1221/Strata/blob/v0.2.38/LICENSE)). RUSTILIO reimplements selected Strata behavior and tests it against tagged v0.2.38. No Strata files, weights, fixtures or kernels are included.
- [Basalt](https://github.com/jesdga95/basalt), a secondary reference for execution and drafting.
- [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Ollama](https://github.com/ollama/ollama) inform the device and offload work. The IQ1 codebook comes from ggml ([MIT](docs/licenses/ggml-MIT.txt)).

RUSTILIO is not affiliated with or endorsed by these projects. More in [scope and lineage](docs/architecture.md#scope-and-lineage).

## What the reference check covers

The reference is built from tagged Strata v0.2.38 (commit `91eb3c22`) scalar CPU code. The claim is about output tokens: the native CPU path picks the same ones on the pinned SQ10 Inkling-2-Mini cases it has exercised.

It does not cover the full 10.47 GB pack, long context, sampling, other models or any device. Some intermediate values fall outside the reference criterion and are [recorded as measured](docs/inkling2-global-prelude.md). Full Strata feature parity is [open](docs/parity/strata-v0.2.38.md). The quickstart does not rerun these comparisons; they are opt-in and need reference data you fetch yourself ([details](docs/inkling2-native-index.md)).

## Latest alpha: v0.1.0-alpha.35

Changed: Enroll CI for real, and give the fleet image a tag contract. The gates workflow now attaches the triggering ref (a tag push had stopped at the wrapper's detached-HEAD binding) and names the runner toolchain for `rebuild.py --ci`; the first fully-enrolled run reports `28 OK, 3 FAIL, 1 NOT_RUN` at 980 checked, where the three FAILs are the tracked proof, completion and validator debt recorded in `ops/ci/GATES.md`. The fleet image tag names its Rust release and framework commit, labels its commits for `podman inspect`, asserts a single toolchain, and the GPU lane refuses a floating base. The late-identity lifecycle regression now measures a whole-file digest, so the bookkeeping check is content-derived instead of depending on filesystem timestamps. Documentation only otherwise: no engine behaviour, model path or speed claim changes.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.35`.

## Release history

Only the latest release record stays in this README. Older records live in the `README.md` at each immutable alpha tag; browse them on the [tags list](https://github.com/TheArchitectit/rustilio-engine/tags).

## License

[BSD 3-Clause](LICENSE). Copyright (c) 2026, TheArchitectit.
