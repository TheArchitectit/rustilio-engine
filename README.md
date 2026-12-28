# RUSTILIO Engine

**Our own engine, built to run models a different way.**

*Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.*

RUSTILIO is an independent local inference engine written in Rust. The goal is to run models larger than your graphics card on hardware you already have, by placing weights and state across GPU, RAM and SSD. Product inference is **GPU-only on open GGUF** weights; RAM and SSD are staging tiers inside a run. The CPU path is the test phase only — fixtures, prototypes and the independent oracle — never a product backend, serving mode or fallback. The point is not to outrun another engine or to copy one. It is to run things differently. That placement is still ahead on the [roadmap](#roadmap). The work so far starts where it has to: how the engine reads and keeps model data, and whether what comes out is right.

- **Fewer pack reads.** In one controlled run, an opt-in 256 MiB cache cut reads from 5,889 to 5,178 and logical read demand by about 882 MB.
- **Our own code and design.** About 24,000 lines of Rust in `src/`, including the native cache layer, text streaming, command line, local chat API, pack verification and file I/O work. A lot of the features are our own design, and we reimplemented some we liked in other projects, starting with [Niko1221's Strata](https://github.com/Niko1221/Strata). No Strata files, weights, fixtures or kernels are included.
- **Output gets checked.** On the pinned Inkling-2-Mini cases it has exercised, the native CPU path produces the same output tokens as a reference built from tagged [Strata v0.2.38](https://github.com/Niko1221/Strata/releases/tag/v0.2.38) CPU code. That is how we test our work on the way to the goal, not full parity. [Scope and known gaps](#what-the-reference-check-covers).
- **62 reviewed slices.** The native baseline was built one slice at a time, and each passed a separate review before it landed.
- **Text comes out.** In the pinned demo, a single `!` generates `pip install`, streamed or all at once, from a test file rebuilt from pinned ranges of the real model pack.

**Status: alpha.** It is not yet a supported model runner, and it makes no speed or fit claim. The full 10.47 GB model pack has never been run end to end.

### Where the work stands (2026-12-27)

- The engine's CUDA fixture kernels run on the 16 GiB Ada qualification cell:
  three fixtures generate and stop at real EOS on the `cuda` backend.
- The real-toolkit NVRTC pair passes 2/2 on both installed toolkits (CUDA 13.x
  and the 12.4 pin) after the discovery assertion was made requirement-
  conformant on a multi-toolkit host.
- The owned portfolio is measured: 13 of 16 manifest rows digested (457.4 GB across 19 backing files,
  whole-file SHA-256, per-shard joins recorded); the three compact decoders are
  absent and unmeasured.
- The first workload contract ran and recorded **FAIL**: no servable path for
  the owned model families (the runtime is pinned to one prototype pack). The
  corpus is frozen and the independent CPU reference produced its numbers on
  the same artifact (reference-side only; not an engine claim).
- The engine still runs no owned model end-to-end. The full 10.47 GB pack has
  still never been run. No speed or fit claim is made.
- P0.2b seeds the gate registry: every P0 and product gate is `NOT_RUN` with a
  named blocker and owner role; the offline matcher check passes on the printed
  CUDA parity literal and rejects doctored lines; the support matrix admits no
  claim. The tracked suite still carries its two open `FAIL`s
  (`completion-audit`, `openspec-proof`).
- Product inference is GPU-only on open GGUF. The CPU work is test-phase
  evidence (fixtures, prototypes, the independent oracle); no CPU product
  backend, serving mode or fallback is planned. A same-cell P5.2 GPU
  qualification is mandatory before any P6.1 release row.

To try it, [run three CPU fixtures](#quickstart) from a clean checkout. No GPU or model download needed. Every rebuild is one wrapped run; see [Before every rebuild](CONTRIBUTING.md#before-every-rebuild).

## Where the ideas come from

- [Strata](https://github.com/Niko1221/Strata), by Niko1221 and the Strata contributors ([MIT](https://github.com/Niko1221/Strata/blob/v0.2.38/LICENSE)). RUSTILIO reimplements selected Strata behavior and tests it against tagged v0.2.38.
- [Basalt](https://github.com/jesdga95/basalt), a secondary reference for execution and drafting.
- [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Ollama](https://github.com/ollama/ollama) inform the device and offload work.

RUSTILIO is not affiliated with or endorsed by these projects. More in [scope and lineage](docs/architecture.md#scope-and-lineage).

## What the reference check covers

The reference is built from tagged Strata v0.2.38 (commit `91eb3c22`) scalar CPU code. The claim is about output tokens: the native CPU path picks the same ones on the pinned SQ10 Inkling-2-Mini-Strata cases that were exercised.

It does not cover the full 10.47 GB pack, long context, sampling, other models or any device. Some intermediate values in the chained global-layer traces fall outside the reference criterion; they are [recorded as measured](docs/inkling2-global-prelude.md), not adjusted. Full Strata feature parity is [open](docs/parity/strata-v0.2.38.md).

The quickstart does not rerun the parity comparisons. Those tests are opt-in and need reference data you fetch yourself. The [native index](docs/inkling2-native-index.md) lists the pins, the inputs and what each test checks.

## How it was checked

For each of the 62 slices, the reviewer replayed the change on the exact accepted base, then rebuilt the reference provider and fixtures from pinned sources. A fast run with debug assertions never stood in for an unoptimized run that timed out.

## What it does today

All of the CPU items below are test-phase evidence (fixtures, prototypes and the
independent oracle), not product serving; the product target is GPU-only on open
GGUF.

- **Runs from input to streamed text.** Give it token IDs or raw text. The engine runs the native cache layer, scores the next token, feeds it back and can stream text as it arrives. One-shot and streaming commands run from a file-backed model pack.
- **CPU fixtures from a clean checkout.** Three small integer models share one runtime and backend contract.
- **Other bounded CPU slices.** Pinned Qwen3.6 ranges generate short continuations and stream them over a loopback chat API. SmolLM2 135M is checked token by token against an independent FP32 reference.
- **CUDA math fixtures.** Fixture kernels match the CPU reference. No model has been run or accepted on a GPU.

Each result is tied to its own artifact and input. A passing case is evidence for that case, not model support, usable context or performance.

## Less work at the file boundary

Measured in one controlled run:

| Change | Result |
| --- | --- |
| Opt-in 256 MiB weight-retention cache | Model-pack reads fell from 5,889 to 5,178, and logical read demand by about 882 MB |
| Opt-in positioned reads (Unix) | Bytes are fetched by offset, without moving the file cursor or issuing pack seeks |

These count how the engine asks for data. They are not measurements of disk traffic, memory use or run time.

## Quickstart

Linux x86-64. The recorded runs used Rust `1.100.1`; it is not a pin or an enforced minimum — a rebuild takes the current official stable Rust and the latest canonical nvdriver identity through the wrapper. Set up the [per-session clean clone and writable toolchain](CONTRIBUTING.md#before-every-rebuild) first. No GPU, CUDA libraries or model download is needed.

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

Other examples are documented in their own guides and run through the same `python3 -B scripts/rebuild.py -- COMMAND` wrapper: the bounded [SmolLM2](docs/smollm2.md) and [Qwen3.6 GGUF](docs/qwen36-gguf.md) test-phase gates; the [native `.strata` path notes](docs/inkling2-native-index.md), a test-phase reference that is not the product format; and the full local pass in [the Claude Code guide](docs/claude-code.md). The native reader does not hash every weight byte, so verify your pack separately.

## Why this is hard

One target, Qwen4-35B-A3B, is a single 38.58 GB file. It does not fit in 16 GiB. Keeping attention on the GPU and streaming the experts helps, but the file also holds a 14.08 GB per-layer embedding table read in 88-byte rows, while memory moves in 4 KiB pages. So the engine has to budget at least three things separately: the spine, the expert banks and the narrow row reads. That planner does not exist yet, and nothing here is a fit claim.

## Roadmap

Product inference is GPU-only on open GGUF; a CPU pack run below is an independent oracle gate for that path, never a product mode.

1. Finish evaluating the head-tile work.
2. Run the full 10.47 GB pack on CPU as an independent oracle check against the reference.
3. Define and review the [evidence rules for the next milestone](docs/ALPHA.md).
4. Verify the device path on named hardware, against the CPU baseline. See the [GPU plan](docs/GPU-PLAN.md).
5. Tiered placement of weights and state across GPU, RAM and SSD, long context and multi-device work, each measured before it is claimed, with a same-cell P5.2 GPU qualification mandatory before any P6.1 release row.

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

## Latest alpha: v0.1.0-alpha.26

Changed: Reconcile five development branches and recover packed Q2_0 rows, scalar quantization references, shard planning, bounded scheduling and CPU test harnesses. The [history index](docs/history/README.md) identifies the preserved tips and superseded work. The engine retains open-handle inspection and Q5_0. CPU reference work does not establish GPU inference, speed or model support. No device workflow was reactivated.

Verify: At `e91476c5f17656e35c56545c3f45378e52d651bc`, wrapped default tests passed 222/222 and all-feature tests passed 382 with 113 ignored; Clippy then failed on fixture loops. The next commit updated those loops, a rustdoc link and historical transcript formatting. Run `bash scripts/check-local.sh` with the required source environment for the tagged tree. OpenSpec proof, provenance and completion checks remain unresolved; no new model or device run is claimed.

## v0.1.0-alpha.25

Changed: Adopt the AIGGP multi-writer workflow for 95 tasks under 13 remaining product slices, retain all 20 parent identities and the live coordination ledger, and add verified main landing and branch retirement. The agent handoff covers worker check-ins, independent review and recovery. This release changes collaboration tooling, not device or model qualification.

Verify: Run `python3 -B scripts/check-release.py` at the tag for `count=0 latest=v0.1.0-alpha.25`, `python3 -B scripts/partition-scopes.py` for 21 partitions, and `python3 -B -m unittest tests.test_finish_work` for safe landing and cleanup. The ledger is live; consult `python3 -B scripts/collaboration.py next` rather than relying on a static claim list.

## v0.1.0-alpha.24

Changed: Close the P1.1 fix round from the independent audit (`docs/review-2026/audit/p11-2026-12-28.md`, five MED and five LOW). The transaction is no longer fail-open: every fallible step, including identity bookkeeping, completes before publish, and an injected late identity failure leaves the store empty with every staged buffer dropped. Shard sets have a real admission route (`load_shards`): a declared multi-file set is joined through the same typed missing/duplicate/conflicting checks, labelled with its component declarations, and each tensor is staged from the shard that declares it; the former one-file "three-shard" fixture is replaced by real three-file sets. A manifest-proven companion is admitted through `load` as one `AdmittedIdentity::WithCompanion` with each part kept in its own file frame (no offset rebasing), multi-part sets are supported, and the base's `expected_parts` are checked against what the companion supplies. Candidate records now carry the full `(dev, ino, len, mtime, ctime, digest, coverage)` tuple. Expected whole-file digests are enforceable at admission: a measured digest must match, and an unmeasured artifact with an expected digest fails closed. The whole-file measure re-verifies the held descriptor before and after the stream. The GGUF adapter documentation now states exactly what is read: a bounded prefix from offset 0 that may overlap the first body bytes when the header is smaller than the window; no tensor body is decoded, hashed or interpreted, and the evidence stays sparse until an explicit whole-file stream. The native adapter's caller-parsed-directory trust boundary and the operator-capability mapping (P1.2a) are explicit gaps in traceability. Tests at this cut: 98 passed / 0 failed default (34 artifact tests), 132 / 0 with `cuda`, 232 / 0 with `--all-features` (108 ignored pinned-asset tests). Synthetic fixtures only; no owned model weight was fetched, read, loaded or run; no fit, speed or quality claim.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.24`; pinned `openspec` 1.14.3 `validate --all --strict` reports `63 passed, 0 failed`; `python3 -B tests/test_prevention.py` reports `PASS prevention gate: rows=6 named_tests=6 append_only=clean`; the AIGGP suite carries only the tracked `completion-audit` and `openspec-proof` FAILs; the fix evidence and remaining gaps are at `openspec/changes/product-core/traceability.md` and `openspec/changes/product-core/evidence/p11/`. This is a maintainer-authorized local lightweight tag at this commit, without a GitHub Release object or history rewrite.

## v0.1.0-alpha.23

Changed: Land P1.1 (SL-0005), the artifact-lifecycle foundation: a checked ingest with the `(dev, ino, len, mtime, ctime, whole-file SHA-256, coverage)` identity tuple and a held descriptor that refuses a same-size, same-mtime different inode; declared shard-count/index/tensor-table joins with typed missing, duplicate and conflicting failures; complete-versus-partial candidate labels with whole-file-versus-sparse evidence recorded without reading a weight body; per-tensor dtype/shape/offset/span truth with advisory label reports and contradictory binding declarations rejected with both facts; one container-neutral `ArtifactView` from bounded GGUF and native adapters (including the real STRATA index bridge), with no container branch in the runtime; staged publish-on-pass load that drops every staged buffer on failure, including an injected post-staging identity failure; and absent component tables recorded as declared dependencies, with the unproven companion set rejected as a base, retained rather than scrapped, and bound only by a proving manifest. Synthetic fixtures only — no owned model weight was fetched, read, loaded or run; the M-13 digest cited in traceability remains the portfolio manifest's measured value and was not re-read. Tests at this cut: 86 passed / 0 failed default (23 new artifact tests), 120 / 0 with `cuda`, 220 / 0 with `--all-features` (108 ignored pinned-asset tests). Honest counts: OpenSpec 63/0 strict, prevention gate PASS (6 rows, append-only clean), test floors green.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.23`; pinned `openspec` 1.14.3 `validate --all --strict` reports `63 passed, 0 failed`; `python3 -B tests/test_prevention.py` reports `PASS prevention gate: rows=6 named_tests=6 append_only=clean`; the P1.1 evidence and remaining gaps are at `openspec/changes/product-core/traceability.md`. This is a maintainer-authorized local lightweight tag at this commit, without a GitHub Release object or history rewrite.

## v0.1.0-alpha.22

Changed: Close release window #22 — the process-integrity window, cut at the cadence stop (O-REV-5). The window's substance is the project's own discipline machinery getting stronger: the prevention gate is now strict (every failure row born valid with `FAIL-` id, evidence, spec path and a resolvable regression test; append-only history audited pairwise), the fix-commit verification rule joins the process guards (write first, assert on the file read-back, then write the message — an in-memory assertion is not a verification), and the registry's schema gap for misfiled rows is documented with the owner's repair decision recorded (preserve every reference; audit window re-anchored at the documented restructure rather than rewriting history the slice-ledger cites). Three slices completed to `accepted` through full independent-audit chains this window (P0.1b portfolio evidence, P3.1a measurement contract, P3.2a resource envelope), and the GA107M laptop GPU class's first cell measurements came back green (CUDA parity PASS, 14 parity lines at 0.0; fixtures and NVRTC 2/2). Honest counts as of this tag: OpenSpec 63/0 strict, prevention gate PASS (6 rows, append-only clean), release test floor green. Still no fit, speed or support claim beyond what is measured — the Qwen4-35B-A3B adapter path (P1.1) waits on the gate registry lane (P0.2b).

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.22`; `python3 -B tests/test_prevention.py` reports `PASS prevention gate: rows=6 named_tests=6 append_only=clean`; pinned `openspec` 1.14.3 `validate --all --strict` reports `63 passed, 0 failed`; the process findings and the owner decision are at `docs/process-findings-2026-12-27.md`. This is a maintainer-authorized local lightweight tag at this commit, without a GitHub Release object or history rewrite.

## v0.1.0-alpha.21

Changed: Close release window #21 — the standard-laptop-class window, cut at the cadence stop (O-REV-5: the batch after `v0.1.0-alpha.20` reached the limit and this tag is the designed recovery). The GA107M laptop GPU class (GeForce RTX 3050 Ti Laptop / 4 GiB, driver 620.85.02, CUDA 13.5.79) is adopted as a **standard support class** (O-REV-12, owner rationale: this laptop class is in wide global use, and the beyond-card design makes an 8 GB-class model on a 4 GB card the mainstream case) and approved as the early-testing GPU cell (O-REV-11). The cell's first measurements are recorded and green: `check-cuda` reports `sm_86` with **CUDA parity PASS — 14 parity lines at 0.0**, the three fixture kernels generate and stop at real EOS (~0.32 s), the real-toolkit NVRTC pair passes 2/2 on the cell's own toolkit, and `cargo test --features cuda` is 97 passed / 0 failed. Cell evidence is labeled by host class only (D-REV-1). The slice ledger meanwhile completed P0.1b and P3.2a to `accepted` (P0.1b through audit, findings fixed, re-verified; P3.2a through the full reject/re-submit/accept repair chain after a fix commit over-claimed its findings — the lesson recorded: a fix message is written after the fix is verified), and P0.2b/P3.1a hold their lanes. The toolchain policy is the repo's own pin (the freshness policy pairs live nvdriver with stable Rust; measurements record the toolchain they ran on — 1.101.0 on the cells here). D-LI-04 is ratified (8k primary / 32k stress), unblocking P2 on the graph.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.21`; `openspec validate --all --strict` on `1.14.3` reports `63 passed, 0 failed`; the GA107M record at `docs/qa/2026-12-27-ga107m-early-cell.md` carries the exact commands and results; the AIGGP suite at the tracked baseline (only `completion-audit` and `openspec-proof` FAIL). No fit, speed or support claim is made for the standard-laptop class — the class's own workload measurements are the next step. This is a maintainer-authorized local lightweight tag at this commit, without a GitHub Release object or history rewrite.

## v0.1.0-alpha.20

Changed: Land the P3.2a resource contract (SL-0011) — a two-class GPU/RAM/SSD budget and demand algebra (observed reserves for real cells; labelled nameplate-plus-margin for the docs-only exercise), physical resident demand versus logical referenced bytes with hardlink/inode dedupe, the KV/recurrent/SWA/repeat/engram/scratch/read-ahead/output terms, the long-context step schedule, fail-before-allocation closure with the limiting term, and the partial-set reject, with worked fit/boundary/overcommit/unknown/partial and beyond-memory cases and the measured Qwen4 three-hardlink dedupe; every real measurement cell stays NOT_RUN under D-LI-05. Record the 8k/32k admission/context unit without ratifying D-LI-04. This window also carries the P0.1b acceptance (portfolio manifest, workload contracts and decisions; audit F1-F7 and N1-N4 closed), the AI-first push/release workflow, and the derived gate fixes. No model, device or driver action; no observed capacity, fit, support or performance claim.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.20`; pinned `openspec validate --all --strict` 63 passed. The wrapped local gate (fmt, test, clippy, release build, three integer fixtures) and the AIGGP suite were run on this cut; the suite carries only the inherited `completion-audit` and `openspec-proof` debts and honest NOT_RUNs. This is a local lightweight tag without a GitHub Release object or history rewrite.

## Release history

Only the latest release record stays in this README. Older records live in the `README.md` at each immutable alpha tag; browse them on [Releases](https://github.com/TheArchitectit/rustilio-engine/releases) or the [tags list](https://github.com/TheArchitectit/rustilio-engine/tags).

## License

[BSD 3-Clause](LICENSE). Copyright (c) 2026, TheArchitectit.

## Sponsor

If the project is useful to you, sponsorship supports continued work:

- GitHub Sponsors: <https://github.com/sponsors/TheArchitectit>
- Buy Me a Coffee: <https://www.buymeacoffee.com/TheArchitectit>
