# RUSTILIO Engine

**Our own engine, built to run models a different way.**

*Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.*

RUSTILIO is an independent local inference engine written in Rust. The goal is to run models larger than your graphics card on hardware you already have, by placing weights and state across GPU, RAM and SSD. Product inference is **GPU-only on open GGUF** weights; RAM and SSD are staging tiers inside a run. The CPU path is the test phase only — fixtures, prototypes and the independent oracle — never a product backend, serving mode or fallback. The point is not to outrun another engine or to copy one. It is to run things differently. That placement is still ahead on the [roadmap](#roadmap). The work so far starts where it has to: how the engine reads and keeps model data, and whether what comes out is right.

- **Fewer pack reads.** In one controlled run, an opt-in 256 MiB cache cut reads from 5,889 to 5,178 and logical read demand by about 882 MB.
- **Our own code and design.** About 24,000 lines of Rust in `src/`, including the native cache layer, text streaming, command line, local chat API, pack verification and file I/O work. A lot of the features are our own design, and we reimplemented some we liked in other projects, starting with [Niko1221's Strata](https://github.com/Niko1221/Strata). No Strata files, weights, fixtures or kernels are included.
- **Output gets checked.** On the pinned Inkling-2-Mini cases it has exercised, the native CPU path produces the same output tokens as a reference built from tagged [Strata v0.2.38](https://github.com/Niko1221/Strata/releases/tag/v0.2.38) CPU code. That is how we test our work on the way to the goal, not full parity. [Scope and known gaps](#what-the-reference-check-covers).
- **62 reviewed slices on the native baseline.** That baseline was built one slice at a time, each passing a separate review before it landed. The current product plan tracks its own, smaller slice registry; the two are not the same count.
- **Text comes out.** In the pinned demo, a single `!` generates `pip install`, streamed or all at once, from a test file rebuilt from pinned ranges of the real model pack.

**Status: alpha.** It is not yet a supported model runner, and it makes no speed or fit claim. On the GPU qualification cell the engine has served an open-GGUF model and answered one real request; no owned model has run end to end, and the pack-path goal is still ahead on the [roadmap](#roadmap).

### Where the work stands (2026-12-28)

- **On the GPU cell.** Fixture kernels generate and stop at real EOS on `cuda`; the real-toolkit NVRTC pair passes on both installed toolkits. The engine also served Qwen3.8 2B Q6_K through `serve-qwen35` and answered one bounded `POST /v1/chat/completions` with non-empty content after printing `CUDA parity PASS (atol=0.00001, rtol=0.00001)`. One request on the qualification cell — not a speed, quality or full-vector-parity claim.
- **The owned portfolio is measured at the file.** 13 of 16 manifest rows digested (457.4 GB across 19 backing files, whole-file SHA-256, per-shard joins recorded); the three compact decoders are absent and unmeasured.
- **What stays open.** No owned model has run end to end, the 10.47 GB pack has never been run, real-pack execution through the packed operators is `NOT_RUN`, and the same-cell P5.2 GPU qualification is mandatory before any P6.1 release row. The first workload contract ran and recorded `FAIL`: no servable path for the owned model families, because the runtime is pinned to one prototype pack (the independent CPU reference ran on the same frozen corpus and produced its numbers, reference-side only). Product inference stays GPU-only on open GGUF: the CPU work is test-phase evidence, never a product backend, serving mode or fallback.
- **What the gates say about themselves.** P0.2b seeds the registry with every P0 and product gate `NOT_RUN` behind a named blocker and owner role, and the support matrix admits no claim. The tracked suite still carries its two open `FAIL`s (`completion-audit`, `openspec-proof`).

To try it, [run the smoke test](#quickstart-a-smoke-test-then-the-gpu-path) from a clean checkout — three CPU fixtures, no GPU or model download — then the GPU commands if you have a card. Every rebuild is one wrapped run; see [Before every rebuild](CONTRIBUTING.md#before-every-rebuild).

## Where the ideas come from

- [Strata](https://github.com/Niko1221/Strata), by Niko1221 and the Strata contributors ([MIT](https://github.com/Niko1221/Strata/blob/v0.2.38/LICENSE)). RUSTILIO reimplements selected Strata behavior and tests it against tagged v0.2.38.
- [Basalt](https://github.com/jesdga95/basalt), a secondary reference for execution and drafting.
- [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Ollama](https://github.com/ollama/ollama) inform the device and offload work.

RUSTILIO is not affiliated with or endorsed by these projects. More in [scope and lineage](docs/architecture.md#scope-and-lineage).

## What the reference check covers

The reference is built from tagged Strata v0.2.38 (commit `91eb3c22`) scalar CPU code. The claim is about output tokens: the native CPU path picks the same ones on the pinned SQ10 Inkling-2-Mini-Strata cases that were exercised.

It does not cover the full 10.47 GB pack, long context, sampling, other models or any device. Some intermediate values in the chained global-layer traces fall outside the reference criterion; they are [recorded as measured](docs/inkling2-global-prelude.md), not adjusted. Full Strata feature parity is [open](docs/parity/strata-v0.2.38.md).

The quickstart does not rerun the parity comparisons. Those tests are opt-in and need reference data you fetch yourself. The [native index](docs/inkling2-native-index.md) lists the pins, the inputs and what each test checks.

Separately, the P4.1a descriptor tests cross-check physical ranges and types with an independent GGUF reader on a synthetic 648-byte F32/Q6_K fixture. They do not decode a real model, execute packed operators or qualify a device.

## How it was checked

For each of the 62 slices, the reviewer replayed the change on the exact accepted base, then rebuilt the reference provider and fixtures from pinned sources. A fast run with debug assertions never stood in for an unoptimized run that timed out.

## What it does today

All of the CPU items below are test-phase evidence (fixtures, prototypes and the
independent oracle), not product serving; the product target is GPU-only on open
GGUF.

- **Runs from input to streamed text.** Give it token IDs or raw text. The engine runs the native cache layer, scores the next token, feeds it back and can stream text as it arrives. One-shot and streaming commands run from a file-backed model pack.
- **CPU fixtures from a clean checkout.** Three small integer models share one runtime and backend contract.
- **Other bounded CPU slices.** Pinned Qwen3.6 ranges generate short continuations and stream them over a loopback chat API. SmolLM2 135M is checked token by token against an independent FP32 reference.
- **CUDA math fixtures.** Fixture kernels match the CPU reference on the
  qualification cell. Beyond the fixtures, the one served Qwen3.8 2B Q6_K chat
  request under [where the work stands](#where-the-work-stands-2026-12-28) is
  the only GPU model result; no model path is accepted and the same-cell P5.2
  qualification is open.

Each result is tied to its own artifact and input. A passing case is evidence for that case, not model support, usable context or performance.

## Less work at the file boundary

Measured in one controlled run:

| Change | Result |
| --- | --- |
| Opt-in 256 MiB weight-retention cache | Model-pack reads fell from 5,889 to 5,178, and logical read demand by about 882 MB |
| Opt-in positioned reads (Unix) | Bytes are fetched by offset, without moving the file cursor or issuing pack seeks |

These count how the engine asks for data. They are not measurements of disk traffic, memory use or run time.

## Quickstart: a smoke test, then the GPU path

Nothing here is a supported runner yet, so the first thing to run is a smoke test: it proves the build and the shared runtime/backend contract on CPU fixtures, which is all the CPU path is for. The GPU path below is what the product work targets; its one recorded success is on the qualification cell.

Linux x86-64. The recorded runs used Rust `1.100.1`; it is not a pin or an enforced minimum — a rebuild takes the current official stable Rust and the latest canonical nvdriver identity through the wrapper. Set up the [per-session clean clone and writable toolchain](CONTRIBUTING.md#before-every-rebuild) first. The smoke test needs no GPU, CUDA libraries or model download.

```sh
git clone https://github.com/TheArchitectit/rustilio-engine.git
cd rustilio-engine

python3 -B scripts/rebuild.py -- cargo test --locked

python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu bigram
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu residual
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu contextual
```

Expected output:

```text
backend=cpu model=bigram tokens=[1, 2] stop=Eos
backend=cpu model=residual tokens=[2, 1] stop=Eos
backend=cpu model=contextual tokens=[1] stop=Eos
```

These are fixture integers, not text, and the CPU path is the test phase only. Dependencies are fetched on the first build.

On a GPU machine with the CUDA toolkit installed, the same wrapper runs the device commands:

```sh
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda -- check-cuda
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda -- run cuda bigram
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda,gguf,local-chat-api -- \
  serve-qwen35 /path/to/model.gguf /path/to/tokenizer.json 8080 128
```

`check-cuda` and the `cuda` fixtures were exercised on the qualification cell, where the fixture kernels match the CPU reference and stop at real EOS. `serve-qwen35` is how the one recorded chat request was served. It binds `127.0.0.1` only and takes a complete open-GGUF model and its matching tokenizer that you supply — no weights ship with this repository. Do not proxy that listener; an explicit, authenticated exposed mode is proposed, not built. Lines beyond that single request — a timed request set, other models, another GPU — are `NOT_RUN`.

Other examples are documented in their own guides and run through the same `python3 -B scripts/rebuild.py -- COMMAND` wrapper: the bounded [SmolLM2](docs/smollm2.md) and [Qwen3.6 GGUF](docs/qwen36-gguf.md) test-phase gates; the [native `.strata` path notes](docs/inkling2-native-index.md), a test-phase reference that is not the product format; and the full local pass in [the Claude Code guide](docs/claude-code.md). The native reader does not hash every weight byte, so verify your pack separately.

## Why this is hard

One target, Qwen4-35B-A3B, is a single 38.58 GB file. It does not fit in 16 GiB. Keeping attention on the GPU and streaming the experts helps, but the file also holds a 14.08 GB per-layer embedding table read in 88-byte rows, while memory moves in 4 KiB pages. So the engine has to budget at least three things separately: the spine, the expert banks and the narrow row reads. That planner does not exist yet, and nothing here is a fit claim.

## Roadmap

The feature roadmap is the dependency-ordered [local inference plan](openspec/changes/local-inference-2026/sprint-plan.md); `python3 -B scripts/collaboration.py next` reports the live claimable queue. Items overlap where that plan's dependency graph allows. Product inference is GPU-only on open GGUF. CPU paths remain fixtures, prototypes and independent oracles, never a product mode or fallback. Possible future graphs are recorded separately as [model candidates](docs/MODEL-CANDIDATES.md) — candidates only, with no support claim and no work authorization.

1. **Verified model core (P1).** Whole-artifact identity and shard joins, checked model adapters, immutable model state with request-owned state, and primary plus contrast graph contracts on one runtime.
2. **Measurement and admission (P3).** Matched quality and performance benchmarks, explicit GPU/RAM/SSD resource budgets, 8k-primary/32k-stress admission, and rejection before an over-budget allocation. Method and resource contracts develop alongside the model core.
3. **Packed and tiered execution (P4).** Mixed per-tensor quantized operators with bounded scratch, then GPU/RAM/SSD residency, read-ahead, spill accounting and cancellation. P4.1 (quant kernels and bounded scratch, PT-0010) is landed; its real-pack execution is still `NOT_RUN`, and the next claimable item is whatever `python3 -B scripts/collaboration.py next` reports.
4. **Local serving (P2).** Model-correct templates, stops, reasoning and structured tools; JSON/SSE behavior; overlapping sessions, cancellation, backpressure and per-session isolation. Near-term: an explicit host exposure — one declared scope (client allowlist, local network, tailnet or all interfaces) behind a mandatory bearer credential and a `Host` allowlist, with loopback remaining the default.
5. **Qualified GPU inference (P5).** Stock fixture qualification, exact Qwen3.8 2B Q6_K calibration parity, then the primary GPU model path with measured transfers, rollback and same-cell qualification. Device work remains separately approved and fail-closed.
6. **Daily-use release and expansion (P6).** A measured Qwen4 daily-use release with quality, tool, error and sustained-performance gates. A second graph, vision parity, speculative verification, wider product surfaces, multi-device and beyond-memory support each require separate qualification.

## How the work is run

Start with the [agent handoff](docs/HANDOFF.md) and [collaboration guide](openspec/COLLABORATION.md).
Run `python3 -B scripts/collaboration.py next` before checkout. Commit and push on
`work/`, integrate only on `main`, then verify and retire the merged branch.
The protected `slice-ledger` stores live events, not a second codebase. Each
person or session owns a clean checkout, its claim, a writable Rustup and Cargo
home, a per-session `NVDRIVER_SOURCE` clone and its own target directory. Before
every rebuild, follow [Before every rebuild](CONTRIBUTING.md#before-every-rebuild):
`python3 -B scripts/rebuild.py -- COMMAND` wraps the whole run and requires the
latest canonical nvdriver tip and latest official stable Rust at run start and
again after the command.

Changes are written as [OpenSpec](https://github.com/Fission-AI/OpenSpec) packages before they are built. The [Agent Guardrails Template](https://github.com/TheArchitectit/agent-guardrails-template) supplies the working rules for agent-written code: separate writer and auditor sessions, evidence labels and fail-closed gates. The [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework) checks the tree against them.

A gate that cannot run reports `NOT_RUN` with its blocker, never PASS. Enforcement is not complete; CI is wired but unenrolled and unproven, so a green workflow is not evidence until its report lines exist. The [topology hygiene gate](docs/TOPOLOGY-HYGIENE.md) keeps infrastructure names out of commits.

## Ways to help

- Run `python3 -B scripts/rebuild.py -- bash scripts/check-local.sh` and report your toolchain identities and the exact output, pass or fail.
- Take one bounded evidence check from `scripts/` and record the result.
- Find a sentence in the docs that claims more than its evidence and fix its label.

See the [contributing guide](CONTRIBUTING.md), the [documentation index](docs/README.md) and the [architecture notes](docs/architecture.md). Earlier alpha notes are in [docs/release-notes.md](docs/release-notes.md).

## Integration safety note

At alpha.18, P0.1b was **claimed**, not submitted or accepted. Do not run the
historical `scripts/nvdriver/` harnesses from that tag or its research parent:
even dry runs can probe the host and GPU. Use current `main`, where the scripts
only report `NOT_RUN HOLD`. The stable Clippy fix also follows the tag.

## Latest alpha: v0.1.0-alpha.32

Changed: Record host-exposed serving as a near-term, owner-prioritized feature. A new requirement, `product-loopback-08`, keeps the loopback bind as the default and allows a non-loopback exposure only when exactly one scope is named — `allowlist` of client addresses, `lan`, `tailnet` or `any` — with a mandatory bearer credential, a declared `Host` allowlist, per-scope client admission and a refusal to start rather than widen an unresolvable scope. It carries seven unticked P2.2c tasks (TK-0096 through TK-0102), a sprint sub-plan and slice-registry rows. The same window resynced the README status to the GPU result, recorded the PT-0010 review verdicts and refreshed the request-lifecycle spec bindings. This is a docs-only proposal: no exposed mode, credential handling, scope resolver or host forward exists yet.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.32`.

## Release history

Only the latest release record stays in this README. Older records live in the `README.md` at each immutable alpha tag; browse them on the [tags list](https://github.com/TheArchitectit/rustilio-engine/tags).

## License

[BSD 3-Clause](LICENSE). Copyright (c) 2026, TheArchitectit.

## Sponsor

If the project is useful to you, sponsorship supports continued work:

- GitHub Sponsors: <https://github.com/sponsors/TheArchitectit>
- Buy Me a Coffee: <https://www.buymeacoffee.com/TheArchitectit>
