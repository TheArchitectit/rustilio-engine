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
- The owned portfolio is measured: 13 of 16 manifest rows digested (457.4 GB across 18 backing files,
  whole-file SHA-256, per-shard joins recorded); the three compact decoders are
  absent and unmeasured.
- The first workload contract ran and recorded **FAIL**: no servable path for
  the owned model families (the runtime is pinned to one prototype pack). The
  corpus is frozen and the independent CPU reference produced its numbers on
  the same artifact (reference-side only; not an engine claim).
- The engine still runs no owned model end-to-end. The full 10.47 GB pack has
  still never been run. No speed or fit claim is made.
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

Integrate code only on `main`. Before starting a slice, read the
[collaboration guide](openspec/COLLABORATION.md) and run `python3 scripts/claims-status.py`.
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

## Latest alpha: v0.1.0-alpha.19

Changed: Close the rebuild-freshness window at the designed cadence stop (the fmt fix brought the count to five; nothing rewritten). Land the paired live-rebuild policy: `scripts/rebuild.py` wraps every rebuild with a run-start nvdriver identity and `--verify-only` handoff on an explicit per-session clone, the official live stable Rust manifest with distinct rustc and Cargo identities (`RUST_VERSION`, `RUST_COMMIT`, `CARGO_COMMIT`, exact `RUSTUP_TOOLCHAIN`), a unique target directory and compiler-substitution refusal; the Cargo build commit is read from `pkg.cargo.version`, never rustc's commit. CI clones the canonical upstream per job through `vars.RUSTILIO_UPSTREAM_URL` (wired-unenrolled), and the fleet image takes per-run Rust identity args with no permanent Rust pin. Product inference is GPU-only on open GGUF with the CPU side test-phase only (D-LI-06 resolved for the GPU requirement; O-REV-1 split: P5.2 device-path second graph, P6.2a a separate GPU product-path release-envelope rerun against the independent CPU oracle, no cross-credit). Collaboration and rebuild documentation updated; derived artifacts regenerated (proof ledger 115/255 proven with 140 unproven debt rows, INDEX, CHECKSUMS, floors, gap-feature bindings, SHA-provenance). No device, model or driver qualification is claimed; no fleet image build or runner enrollment occurred.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.19`; `openspec validate --all --strict` 63 passed; `tests/test_rebuild.py` 18 OK, `test_gate_wiring.py` 8 OK, `test_nvdriver*` 67 OK, prevention gate 5/5, slice-ledger 23 checked at tip 61cf58f9. The wrapped gate ran nvdriver run-start/handoff PASS at `f8fcb105` and rust stable 1.101.0 before `cargo fmt --check` caught the one defect this window fixed. The product-plan checker stays at its inherited red baseline; completion-audit and proof-gate debts are not certified by this cut. This is a maintainer-authorized local lightweight tag without a GitHub Release object or history rewrite.

## v0.1.0-alpha.18

Changed: Recover the overdue window after alpha.17 (37 counted changes before integration, limit five). Integrate the shared claim workflow and historical approvals on main. All 20 slices target main; P0.1b remains under review, not accepted. The two historical approvals cover documentation only. Preserve the process registry and bind three corrections to named prevention checks. No device, model or driver qualification is claimed.

Verify: Run `python3 -B scripts/check-release.py`, `python3 -B scripts/slice_ledger.py check` and `python3 -B scripts/check-openspec-sync.py --repo .`. The merge preparation checked 22 map entries and five named prevention tests. The earlier proof and completion gates failed; this cadence cut does not certify those gates or approve new work.

## v0.1.0-alpha.17

Changed: Close release window #17 — the conformance and qualification window, cut at the cadence stop (O-REV-5: the batch after `v0.1.0-alpha.16` reached the limit and this tag is the designed recovery, nothing rewritten). The pinned openspec `1.14.3` strict validator went from `20 passed / 43 failed` to **`63 passed / 0 failed`**: every `## Closure` section dissolved into per-requirement rows byte-for-byte (100 rows, `implementation_audit` bindings preserved), 34 over-long requirements restructured with examples in scenarios, 35 split-off requirements minted ids under the owner ruling O-REV-7 (the recorded D-1 change-slug scheme; legacy hand-clipped ids grandfathered), five archive-refused deltas dispositioned as recorded pairings, and the size findings cleared to zero over hard limit (a reasoned override for the one-file `slice_ledger.py`, a real trim of `local_chat_api.rs`, the `preflight` suite split with all 15 tests preserved). Owner ruling O-REV-8 made D-REV-2 strict and tree-wide: the legacy inkling2/qwen36 success-path doubles are gone, success now runs through the shipped deterministic fixtures and real seams (tests grew: 61 default / 192 all-features / 95 cuda), with one cuda-conditional residual named. Owner ruling O-REV-9 approved the device cells and named the 4080 SUPER the primary goal: the engine drives the Ada qualification cell (`backend=cuda` fixture runs, wall ~0.15s) and the real-toolkit NVRTC pair passes 2/2 on both installed toolkits (CUDA 13.x and the 12.4 pin) after the discovery assertion was made requirement-conformant (it had asserted the fixture must win over newest-first discovery, impossible on a multi-toolkit host; the per-version proof stays in the pin test). The alpha.13–16 tags were re-anchored onto this line with `cherry-pick -x` provenance and the SHA-PROVENANCE rows recomputed at the reconciliation anchor; the release-cadence gate is green on the whole tag set. Registration closed the invisible-denominator gap (product-measurement and 22 inkling2 packages now carry ids, closure rows and SPRINTS rows). Tooling: pytest and the pinned openspec `1.14.3` installed as the validation of record (the local `1.13.2` skew is closed as a process finding). No task box is ticked by this note; the audit owns ticks. Tracked reds stay honest: completion-audit and proof-gate at their documented baselines.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.17`; `openspec validate --all --strict` on `1.14.3` reports `63 passed, 0 failed`; `cargo test --locked` green (61), `--all-features` green (192/0/108 ignored), `--features cuda` green (95/0/2) with the real-toolkit pair 2/2 under `RUSTILIO_NVRTC_FIXTURE` at both `libnvrtc.so.13` and `libnvrtc.so.12`; the AIGGP suite at the tracked baseline (only `completion-audit` and `openspec-proof` FAIL). This is a maintainer-authorized local lightweight tag at this commit, without a GitHub Release object or history rewrite.

## v0.1.0-alpha.16

Changed: Close release window #16 at the designed five-change cadence stop. `1aac5be` adds the P0.1a immutable `188dfde` baseline ledger, the measured `582794f` docs-only distinction, reference provenance, all nine non-baseline snapshots and the drift record; its independent audit PASS accepted tasks 1.1–1.2 and reproduced the source/citation checks. `05d65a8` declares the P0.1b portfolio manifest and workload targets before results for all eight named model families, including the Qwen3.8 2B first-calibration item, alias/deduplication controls, DeepSeek partial-set rejection and the open D-8 sample-floor `NOT_RUN`. Its source-provenance correction measures that the two local-model review paths are post-pin documents, not baseline trees. The second independent review returned PASS WITH FINDINGS with all 33 spec scenarios satisfied and both findings corrected: exact sub-block/context ordering and the moving-branch retrieval labels in `75e8274`. The second audit attestation and tasks 1.3–1.4 ticks were not yet written when `75e8274` landed; its commit message anticipated rather than included those artifacts, this note records that chronology honestly, and the next-window audit receipt will carry the actual edits. At this tag no task tick is claimed for P0.1b. `bd983aa` preserves the detailed append-only failure registry byte-for-byte in gitignored `infra-info/failure-registry.md`, replacing its tracked copy with a sanitized redirect while keeping `.guardrails/failure-registry.jsonl` as the distinct regression-gate input. No registry gate is waived and no existing commit, tag or visibility changes. Offline gates: product plan and 30 tests, 34 release tests, OpenSpec 63/63, checksums 77/77 and traceability 0 unhandled pass; the proof baseline stays 29/62 with 34 honest-red failures. No owned GGUF model load or generation is claimed; the existing CUDA and fixture results are not model inference.

Verify: `python3 -B scripts/check-release.py` at the tagged commit returns `PASS count=0 ... latest=v0.1.0-alpha.16` with no alpha.16 recovered-overrun WARNING: a window of exactly `count=5` triggers candidate refusal (`>=`) but not the post-tag recovered warning (`>`). Candidate mode before this tag refused with `cadence overrun: count=5 ... create v0.1.0-alpha.16 now`. `python3 -B scripts/check-product-plan.py`, `python3 -B tests/test_product_plan.py`, `python3 -B tests/test_release.py` and `openspec validate --all --strict` pass at the release head. This is a maintainer-authorized local lightweight tag, without a GitHub Release object or history rewrite.

## v0.1.0-alpha.15

Changed: Close release window #15 before its audit records can cascade past the cadence limit — four counted content commits, with this release commit the fifth (the window reaches the limit exactly at the cut, and the tag is the gate's designed recovery answer; nothing rewritten). `c64272e` records the same-day second supervised nvdriver bring-up window: the unchanged fixture binary PASS 3/3 under `nvidia_rs` with both bridges resident (every parity delta zero, `driver=nvdriver (proc_version)`), the first non-fixture compute evidence (custom `sm_89` vector-add, exact results, 4/4 consecutive), and two root-caused transition failure modes (the stale-node `char-major-195-*` stock-autoload vector; the sticky procfs skip behind NVML's "GPU access blocked" error), with `docs/BENCH.md`'s window log gaining the second-window entry. `8fcd5f6` carries the combined single-auditor post-commit audit of `05c7cb9`+`1958e38` and closes failure-registry rows PROC-02 (GPU testing ran, measured) and PROC-05 (Ada GSP prerequisite satisfied), adding PROC-07 for the window-14 cadence overrun that alpha.14 recovered. `e86a8e5` measures the full engine gate set on the current stable Rust 1.101.0 — `cargo test --locked` 44/0/0, `--all-features` 174 passed / 0 failed / 108 ignored, `--features cuda` 77/0/2 identical to the 1.100.1 cell, `cuda,local-chat-api --lib` 32 passed / 1 ignored, both recorded clippy forms clean, strict all-features clippy WITHOUT `-A clippy::needless_range_loop` at zero warnings (the lint does not fire; no code edited), fmt clean, release build green, real-toolkit NVRTC tests reproducing both toolkit cells including the recorded discovery host conditionality — and the alternate-driver-support texts plus `docs/claude-code.md` now cite the measured cell instead of the unmeasured-matrix caveat. `9004f13` records the alpha.14 follow-up audit (PASS WITH FINDINGS, process-only: claims upheld, addenda strictly append-only, D-REV-1 clean, zero ticks) and PROC-03's documentation disposition. No task row was ticked by any commit in this window; the single auditor owns ticks. Suite evidence at this head: checksums 77/77 + spec-index + version-truth + traceability clean (all reporting 775 files), `openspec validate --all --strict` 63/63, 34 release tests, proof ledger rebuilt 29/62 (honest-red 34-failure check baseline, not waved).

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.15` and the labelled WARNING `release v0.1.0-alpha.15 recovered an overrun: window count=5 reached limit=5` (the fifth counted change is this release commit itself — the heading demotion makes the release commit count, so any window cut at four changes reaches the limit exactly at its cut). Candidate mode at this commit validated the note itself and then refused with the designed `cadence overrun … recover with v0.1.0-alpha.15 now, without rewriting history`; the tag is the maintainer-authorized cadence cut, a local lightweight tag at this commit, no GitHub Release object.



## v0.1.0-alpha.14

Changed: Close release window #14 and recover its cadence overrun (window count=28 against limit=5; the post-commit audit-correction cascade ran the count past the limit before the tag, and the release gate's designed refusal is answered by this tag, with no history rewritten). Substance of the window: the nvdriver lane was re-derived and provisioned on this cell — `d19d300` adds `nvdriver-cell-provisioning` (owner decisions, fail-closed preflight), `f84ac4d` re-derives the lane's state/classes/labels with the landed G0 preflight, `8030352` corrects its carve-out and descriptions, and `05b6a12` records the stock fixture re-measure and the first blocked nvdriver module build attempt. `7140fab` closes the cargo-evidence pause with a measured cell (pinned 1.100.1: 77 passed / 0 failed / 2 ignored, both clippy forms clean, the real-toolkit NVRTC tests green on CUDA 13.1 and on the 12.4 pin) plus the `FAIL-SONAME-TEST-RACE` append-only registry row (fix `fc5c09d`, named regression test, prevention gate rows=3 named_tests=3) and `0de3b73`'s tree-wide rustfmt close-out. The rest is the automatic post-commit audit chain: `d6a9a93` corrects the 15 audit findings of the nvdriver-lane landing, `6c241cd`..`2b4b855` repair the placeholder guard and route every not-started row to the correct settlement (hardware rows D-4, non-hardware rows D-8), and `1958e38` appends the owner-reported 2026-12-26 process failures to the failure registry as PROC-01..PROC-06 (invented parallel package dropped; GPU testing deferred instead of run; old-toolchain SIGILL builds; Strata attempts; the Ada firmware prerequisite; the unneeded model fetch) — no task row was ticked by any commit, the audit owns ticks. Errata carried with the tagged texts untouched: the tagged alpha.13 note below reads "the tagged alpha.12 note above" where the newest-first layout means "below" (the alpha.6 record uses the direction correctly); and `44040e6`'s tagged message overclaimed its own placeholder guard ("smaller complete design", "unreachable" entries) — `2b4b855` records that erratum and restores the compact-whole match layer the parent had dropped. Suite evidence at this head: checksums 77/77, spec-index and version-truth OK, traceability 0 unhandled, `openspec validate --all --strict` 63/63, six stdlib test modules pass (34 release tests, 7 redaction tests, 60 synchronization tests, 30 product-plan tests, prevention gate and its 15 tests), proof ledger rebuilt 29/62 proven (`--check` at its honest baseline of 34 failures, not waved).

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.14` and prints the labelled WARNING `release v0.1.0-alpha.14 recovered an overrun: window count=28 reached limit=5`. Candidate mode at this commit deliberately refused with the gate's designed `cadence overrun … recover with v0.1.0-alpha.14 now, without rewriting history` after validating the note itself; the tag is the maintainer-authorized cadence recovery, a local lightweight tag at this commit, no GitHub Release object.



## v0.1.0-alpha.13

Changed: Close release window #13 — the overlay gate's last fail-open shapes and the records that misdescribed them. The post-release audit of alpha.12 found the rule-compile gate still certifying a context-only rule (the scanner compiles `rule.pattern` unconditionally, so a missing pattern matches every line) and silently dropping present-but-non-string fields; both now fail closed by name, `OverflowError` and `RecursionError` produce named errors instead of tracebacks, a whitespace-only pattern is accepted exactly as the scanner runs it, and the supported disable-only overlay — the `enabled !== false` off shape — passes again. Correction carried from the tagged alpha.12 note above: it reads "three rules were silently inert"; the truth is two rule_ids, `PREVENT-DRV-002` and `PREVENT-DRV-003`, carried inline `(?i)` across the three rewritten strings. Four delta-free packages gained the validator's `skip_specs` remedy, and the 53→62 count history is corrected inline and in dated notes (five delta-bearing packages to 58/4, then the four flags to 62/62), so `openspec validate --all --strict` is 62/62 at this head. Four post-commit/post-release audits ran automatically after the first four landings (5, 10, 5 and 2 findings raised; every confirmed finding corrected) — the last a bullet that conflated `1284782`'s inline rewrites with `ec4baff`'s corrections, now split by commit. Suite: 20 prevention tests, gate `PASS prevention gate: rows=2 named_tests=2`; checksums 77/77; regression clean; proof gate at its honest baseline of 34.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.13`.




## v0.1.0-alpha.12

Changed: Close release window #12 — the dead prevention rules made live, and the gates that could not see them. `PREVENT-DRV-002` and `PREVENT-DRV-003` carried inline `(?i)`, which Node's `RegExp` rejects and the scanner swallowed, so three rules were silently inert while the Python-only suite stayed green. The three strings are rewritten flagless, the prevention gate now compiles every enabled overlay rule under both engines, and the check runs inside the gate that `check-release.py` invokes — a reintroduced inline flag fails the gate by name (measured), and the probe is repeated here rather than assumed. A present overlay must also be non-empty, well shaped, carry a real regex field and a severity the scanner loads (`critical`, `error` or `warning`), or the gate fails closed; four mocked transport branches pin the node path. The rule semantics are pinned by positive, mixed-case and boundary-negative samples that both engines must agree on (ASCII class), the fixtures carry their reasons, and a failure-registry row records the class. Three independent audits ran automatically after each landing (19, 15 and 5 findings raised; every confirmed finding corrected): the commit that added the guard itself failed to wire it into the gate, and the next one re-opened a fail-open shape — both caught and closed, with the by-path test loader that the split module broke restored. The provenance manifest is recounted (16 pinned, 46 recorded) and the wave-3 package resolves `pinned`. Suite: 19 tests, gate `PASS prevention gate: rows=2 named_tests=2`; checksums 77/77; regression clean; proof gate at its honest baseline of 34.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.12`.

## License

[BSD 3-Clause](LICENSE). Copyright (c) 2026, TheArchitectit.

## Sponsor

If the project is useful to you, sponsorship supports continued work:

- GitHub Sponsors: <https://github.com/sponsors/TheArchitectit>
- Buy Me a Coffee: <https://www.buymeacoffee.com/TheArchitectit>
