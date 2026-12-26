# RUSTILIO Engine

*Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.*

RUSTILIO Engine is being built so one ordinary machine can run a language model that is larger than its graphics card. You own the weights, you have one consumer GPU and some system RAM, and you would rather run the model locally than send every request to a hosted API. The engine's job is to make that possible without pretending the hardware is bigger than it is.

The question we keep coming back to is concrete: can you use a 38.58 GB model with a 16 GiB card? Qwen4-35B-A3B is one 38,576,714,016-byte GGUF file. You cannot load it into 16 GiB. The engine has to decide what stays in GPU memory, what sits in RAM, what remains on disk, and what is read just before it is needed — then stand behind that decision.

**Status: alpha development.** Alpha starts at `461c9ca`, the merge of the native baseline `f077294` and the research line `1425ee1`. It is not a release, not a supported model runner, and not a fit or speed claim.

## Why expert offload alone falls short

The usual answer is to keep attention and shared weights on the GPU and stream the expert tensors. It helps, and it is not enough, because the model is not just experts plus a spine.

Start with the bytes. In the Qwen4 file, the attention and state-space spine, root token embedding and small tensors come to 3,140,578,816 bytes — about 2.925 GiB. The expert tensors across all layers are 21,344,813,056 bytes. The third class is a 14,080,315,392-byte per-layer token embedding table whose packed rows are 88 bytes each. That table is neither spine nor expert, and it exposes the problem.

An 88-byte row does not arrive as 88 bytes. Memory moves in 4 KiB pages, and a row starting at offset 4,080 crosses a page boundary, so one row can touch two pages. Page traffic is therefore not bounded by 4,096 bytes per row; it depends on row alignment and on how gathers coalesce, with read-ahead a separate budgeted choice. Keep the whole table resident and the non-expert data is 16.04 GiB before KV or workspace; stream it naively and page traffic can swamp the payload.

So the design has to separate at least three placement units — spine, expert banks, and narrow row gathers — and budget them independently. None of this is measured model execution yet. The planner that would enforce a placement does not exist, and the choice of Qwen4 as the primary target is still undecided. The header arithmetic is real; the fit is not.

## Quickstart

Linux x86-64; the current toolchain is Rust `1.101.0` (latest stable), which is not an enforced minimum. The engine builds and runs recorded in `docs/BENCH.md` were built with `1.100.1`; the nvdriver module measured in the bring-up window was built with `1.101.0`. No GPU, CUDA libraries or downloaded model is needed, and `--locked` uses the committed `Cargo.lock`.

```sh
cargo test --locked
cargo run --locked -- run cpu bigram
cargo run --locked -- run cpu residual
cargo run --locked -- run cpu contextual
```

```text
backend=cpu model=bigram tokens=[1, 2] stop=Eos
backend=cpu model=residual tokens=[2, 1] stop=Eos
backend=cpu model=contextual tokens=[1] stop=Eos
```

These are fixture integers, not text. The contextual model is genuinely prefix-sensitive: starting at BOS, it predicts 1 or 2 from the parity of earlier 1 tokens. `bash scripts/check-local.sh` runs the release gate, formatting, both test suites, Clippy, a release all-feature build and the fixture CLI in one command. It goes beyond the CPU fixtures but runs no device command. Dependencies are fetched on the first build; after that the default path needs no network.

## What works today

- **Fixture CPU runtime.** Three small original integer models share one runtime and backend contract. This is the demo that runs from a clean checkout.
- **Native Inkling CPU slice, opt-in.** With `strata-native-index` and `inkling2-tokenizer`, a pinned Inkling-2-Mini SQ10 file turns the raw prompt `!` into IDs `[31274, 151056]`, decoded as `pip install`; stderr reports `backend=cpu tokens=2 stop=TokenLimit`. The stream command flushes each non-empty UTF-8 delta as it is decoded. Only that pinned request and short context are covered — not the full 10.47 GB pack, long context, sampling, chat format or native EOS.
- **Qwen3.6 CPU slices, opt-in.** Pinned `Qwen3.6-35B-A3B` ranges generate greedily; the independent evaluator continues `The capital` as ` of the United`. A loopback SSE server streams `Hi` as `Hello!` over the local chat API. Both are bounded, file-backed CPU proofs, not deployment or model-parity claims.
- **SmolLM2 135M bring-up.** A short raw-text completion is checked token by token against an independent eager FP32 Transformers oracle.
- **CUDA fixture parity only.** The math fixtures matched the CPU reference on a stock driver at `atol=rtol=1e-5`. That covers fixture kernels on one device, not a model on a GPU.

Every result above is pinned to its own artifact and input. A passing case is evidence for that exact case; it is not model support, usable context or performance.

**[Benchmarks](docs/BENCH.md)** records each measured device window per cell and driver lane — the stock nvidia lane and the nvdriver lane side by side, never cross-credited. It is the growing evidence that this project works on real hardware: today the 16 GiB Ada cell's fixture gate passes every parity delta at zero on both lanes — the stock rows from the supervised fixture-parity window, the nvdriver rows from the supervised driver bring-up window. The rows the nvdriver lane itself must supply (its pre-provisioned host's CI runs, NVRTC on the lane, model parity) stay honestly `NOT_RUN` until that cell is provisioned.

## Where alpha goes next

The first milestone is not a feature. It is defining and reviewing P0 evidence for the proposed `local-inference-2026` plan: what is pinned, what counts as PASS, FAIL or NOT_RUN, who owns each undecided row, and where the raw artifact lives. After that comes a thin vertical slice — whole-file identity on the owned Qwen3.8 2B Q6_K calibration artifact, byte algebra on that same object, one graph's KV/recurrent state against an independent CPU oracle, then one matched prefill and decode cell with a real EOS stop. Qwen4 stays the primary target and is qualified later, not first.

On the GPU side the current lead engineering target is Rust `nvdriver`, the clean-room kernel driver under the unchanged NVIDIA userspace (`libcuda`, NVML and NVRTC are the same NVIDIA libraries as on the stock driver, not a second backend). It is the lead target, not a default and not yet a supported backend; every claim still needs a same-cell hardware pass, with the stock driver kept as the control. Driver work tracks the live upstream tip rather than a frozen commit: `python3 -B scripts/check-nvdriver.py` refreshes and validates the checkout, and `--expect <sha>` fails at handoff if the identity moved since the run began. See [the GPU plan](docs/GPU-PLAN.md).

The user-level outcome we are aiming at: point the engine at a file you already own, ask a question, and get tokens back on hardware you can afford, with a clear account of what was read from which tier. Long context, quantized device kernels and multi-device splitting come later, each measured on real hardware before it is claimed.

## Releases

Aim for **one to three changes per alpha**. At five, the local check fails until a valid release tag closes that batch. Each `v0.1.0-alpha.N` tag needs a fresh note here explaining what changed and how to verify it. See [the release guide](docs/RELEASING.md) for what counts and how to check a candidate without publishing it.

## Latest alpha: v0.1.0-alpha.16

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




## v0.1.0-alpha.11

Changed: Close release window #11 — the first supervised device-parity window and the all-OpenSpec review. Under the owner's ruling the device envelope is amended to two run classes (qualification, model-workload and unattended runs keep the full recorded-safety envelope; an attended, owner-supervised fixture-parity check may run under a recorded readiness record and never feeds a P5 row or crosses lanes), and `docs/BENCH.md` is the per-cell, per-lane bench surface the owner asked for. The window measured on the A16 cell under the stock lane: `check-cuda 0` PASS with 14 fixture deltas all `0.00000000e0` (0.18 / 0.19 / 0.18 s wall), the prepared-logit bigram/residual/contextual fixtures byte-exact against their CPU references, and an NVRTC compile-success matrix against both real toolkits (12.4.127 and 13.1.115: 3 PASS, 1 expected fail-closed because discovery selects the 13.1 toolkit). The nvdriver lane is NOT_RUN in every row — no pre-provisioned cell exists yet, and provisioning it is the named resume goal before any public opening. Three independent audits ran automatically after each landing: the D1 audit confirmed and corrected twelve findings (including a tagged-block restore and a D-REV-1 identity scrub), the correction verification upheld twelve of thirteen checks, and the review-wave audit confirmed nine of ten (all corrected; the window's `SHA-PROVENANCE` row resolves `pinned`). The all-OpenSpec review record (`docs/review-2026/all-openspecs-review-2026-12-26.md`) covers all 62 packages, fourteen global issues and a ranked resume queue. Builds were resumed throughout; rustfmt and pytest remain absent from the toolchain.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.11`.


## v0.1.0-alpha.10

Changed: Close release window #10 — the PR #4 landing and its audits. Contributor wizzense's PR #4 lands through a credit-preserving merge commit (`19e8f13`, second parent `ea5d23db`, PR state `MERGED` on GitHub): the GGUF `Kind::Q5_0` support, its byte-exact row-geometry test, the `product-efficiency/design.md` arithmetic correction and the valid rustfmt hunks are pulled in as-is, and the superseded hunks (dev/ino tuple check, 20 ms ctime-tick sleep, pre-AUD-12 clippy reshape) are re-laid over with the stronger Stamp + `VerifiedPack` verified-read chain. The over-width multi-arg `assert_eq!` fmt-debt class is fixed by measurement (three binding-extracts at the 1150/1150 hard override, two vertical splits at 360/500), the two unverified layout internals (`qwen4exp.ple.layers = [1]`, the hash-heads structure) are labelled with issue-#3 provenance under `openspec/changes/external-pr4-integration/addendum-pr4-design-claims.md`, and "prime-sized" is dropped as arithmetically unsupported. The landing's independent post-commit audit (six dimensions, 12 confirmed findings, 0 refuted) corrected the package prose, mechanically regenerated `SHA-PROVENANCE` at `cb2b673` and ticked the eight landing rows it verified; the alpha.9 post-release audit record opens the window. Builds resumed mid-window (one transient rustc SIGSEGV cleared on rebuild); rustfmt and pytest remain absent from the toolchain.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.10`.


## v0.1.0-alpha.9

Changed: Close release window #9 — the requirement closure tables and the audits that hardened them. The completion-audit closure rows land for all fifteen delta specs (64 requirement rows over 62 distinct ids, 123 scenarios, 253 named tests), recording each requirement's implementation and verification with honest `NOT_RUN` prose wherever no executable proof exists, and the proof gate's static bindings rise to 29 of 62 proven. The independent post-commit audit of that wave ticked only the regeneration ceremony it could measure (task 5.11) and corrected four requirement rows it found overstating their implementation: the device description reports the observed facts but never the driver version or a CUDA runtime version, the nvdriver lane template cannot pass as written, the lane policy test reads workflows and scripts but not the relocated template, and three preflight rows carry structural-review second scenarios. Its follow-ups land too — `openspec/STATE-VOCABULARY.md` defines `DONE`/`PARTIAL`/`RECORD` and the audit-owned tick rule, and the stale close-out figures are resynced across the gate book and the evidence-governance package — and the post-release audit of `alpha.8` plus the regenerated `SHA-PROVENANCE` manifest complete the window. cargo rows stay `NOT_RUN` while builds are paused under the page-cache investigation.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.9`.

## v0.1.0-alpha.8

Changed: Close release window #8 — external-audit wave 4 and the verified-read binding it forced. The four open safety and supply-chain findings are remediated: AUD-03 retains the verified `File` and serves every read from the verified inode via `/proc/self/fd` with an identity tuple check; AUD-07 compiles the CUDA loader interposer and NVRTC discovery only on Linux with a named `compile_error!`; AUD-12 removes heap allocation from `interposed_open`; AUD-10 pins `libloading = "=0.9.1"` to the resolved lock entry, and `rust-version` stays recorded as the GAP-DRV-06 owner question. The post-commit audit of that wave confirmed the residual it could not close — an in-place rewrite with mtime restored inside one coarse-timestamp tick — and the addendum decides the honest fix: the startup pass builds a per-chunk SHA-256 table and the factory returns a `VerifiedPack` reader whose every read re-hashes its covering chunks, refusing tampered bytes with `InvalidData`. The audit then found the GGUF header/index prefix still parsed from the raw handle; it now reads through the same verified reader before `Index::parse_prefix`, so header bytes that steer every later read are bound to the startup hash too. Both follow-up audits ticked only what they could prove and left the operator procfs doc and the Containerfile digest pinning open with their named blockers. The proof ledger stands at 29 of 62 proven; cargo rows stay `NOT_RUN` while builds are paused under the page-cache investigation.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.8`.

## v0.1.0-alpha.7

Changed: Close release windows #6 and #7. Window #6, as tagged in `v0.1.0-alpha.6`, also carried GAP-DOC-02 and two code commits — the self-defeating single-export test fix and the interposer-test move with its re-derivation — beside the two documentation gaps and the audit pass; the note below is left as tagged, and the dated correction is [docs/review-2026/corrections-2026-12-25.md](docs/review-2026/corrections-2026-12-25.md). Window #7: the three remaining engineering-owner rulings are bound to requirement ids `gate-int-05`, `alpha-rel-03` and `chat-api-02`, the two with executable requirements carrying source markers in `tests/test_release.py` and `tests/local_chat_api.rs`; and the six findings of the independent review of that wave are applied. The recovered-overrun notice is now strict, so a window that spends its whole budget is no longer reported as an overrun — the gate had printed that phantom notice for alpha.3, alpha.5 and alpha.6 at exactly the limit — with a boundary test that fails against the old comparison and passes against the fix. The bound Rust chat test now also covers the accepted single-budget and equal-pair spellings. The driver docs describe the planned detail print instead of a landed one. The proof ledger stands at 29 of 62 proven (`gate-int-05` unproven: no executable surface); cargo rows stay `NOT_RUN` while builds are paused under the page-cache investigation.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.7`.

## v0.1.0-alpha.6

Changed: Close release window #6 — two documentation gaps and one audit pass, no code change. GAP-DOC-01: the first-green gate now names the literal the probe actually prints. The parity gate prints `atol=0.00001, rtol=0.00001` from a `const f32 = 1e-5`, and the sprint step, the engine design sample line and the CI runner doc now say `0.00001` with the display explanation, the real `println` anchors, and a demonstrated `grep -Fq` that accepts the real PASS line and rejects a doctored one. GAP-DOC-03: the local chat-stream doc now names the pinned model by size and SHA-256 — the same object the `serve-qwen36` gate enforces — instead of pointing at a directory. The post-commit audit of `fd1fca9` then corrected eight stale statements it verified against code: the test-module declaration is `src/cuda_soname.rs:125-127`, the module file is 127 lines, an un-narrowed substring count reads 2, the None arm is `:51`, the retry is `:115`, and two research-doc citations now point at the calls rather than comments. No requirement row was ticked or unticked; the ledger stands at 27 of 59 proven. Cargo rows stay `NOT_RUN` while builds are paused under the page-cache investigation.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.6`.

## How the work is run

Day-to-day work follows three public projects, each doing a different job.

[OpenSpec](https://github.com/Fission-AI/OpenSpec) is how a change is written before it is built: proposal, design, spec deltas, tasks and traceability, so a feature has a reviewed shape instead of appearing in one large diff. The [Agent Guardrails Template](https://github.com/TheArchitectit/agent-guardrails-template) supplies the practices that keep agent-written changes honest — separate writer and auditor sessions, evidence labels, fail-closed gates, one diff per state change. [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework) provides the DevGate tooling that checks those practices against the tree, with its scope and gate inputs tracked here. The failure registry is enforced the same way in-tree: `tests/test_prevention.py` validates the append-only `.guardrails/failure-registry.jsonl`, runs each regression it names, and blocks any workflow under `.github/workflows/` that carries an alternate-driver marker, whatever its trigger.

One concrete example of what that means in code. WHEN a build has no CUDA feature enabled, THEN `check-cuda` must exit non-zero with `built without CUDA`; it must not quietly run the CPU path. That rule is asserted in `tests/cli.rs`, and it matters because a silent fallback would turn "tested on device" into a false claim. The same shape applies to evidence: WHEN a claim lands in a document or a sprint note, THEN it is labelled inspected, measured, inferred or unverified, with the command or path that produced it. A green gate at an older commit is stale; a gate nobody could run is `NOT_RUN` with a named blocker, never PASS.

We do not claim complete enforcement. The overlay, the OpenSpec CLI and the Rust gates are wired in. A gate whose local tooling is missing reports `NOT_RUN` with a named blocker rather than passing.

`openspec/gate-config.json` is an advisory DevGate overlay: its `specs` map is empty, so it sets no per-spec mode and grants no waiver. The enforceable suite is the 30 AIGGP gates described in [the gate wiring contract](ops/ci/GATES.md), and the overlay's advisory default relaxes none of them.

## Ways to help

- **Reproduce a gate and report the exact output.** Run `bash scripts/check-local.sh` on your toolchain and open an issue with the versions and any diff. A clean pass on another CPU or toolchain is useful, and so is a clean failure.
- **Take one bounded evidence gate.** Each pinned path has a small script under `scripts/` and a note under `docs/`. Picking one up means running it against data you own and recording the result.
- **Correct one claim.** Find a sentence in the docs that asserts more than its evidence and give it the right label. That is real work here, not busywork.
- **Pick up recovered design work.** Two pinned PR snapshots hold verifier semantics, negative controls and an FFN bank-ceiling measurement; the [PR recovery notes](docs/review-2026/pr-recovery.md) map what is reusable and what was only reported.
- **Answer a technical question.** With 88-byte rows and 4 KiB pages, what is the smallest read-ahead that keeps a row gather from becoming a page storm while still keeping the SSD queue busy? A measured answer on any owned table would change how the planner is built.

The [contributing guide](CONTRIBUTING.md) has the branch, audit and handoff rules. The [documentation index](docs/README.md) is the map. Start with [the alpha guide](docs/ALPHA.md), then [the sprint dispatch guide](openspec/SPRINTS.md) if you want to claim a sprint.

## Scope

RUSTILIO owns execution and the placement of weights, state and compute for a run. Request routing between models and agent orchestration stay in separate projects. Models are inputs to one operator and backend contract. The [architecture note](docs/architecture.md) covers boundaries and lineage.

## Sponsor

If the project is useful to you, sponsorship supports continued work:

- GitHub Sponsors: <https://github.com/sponsors/TheArchitectit>
- Buy Me a Coffee: <https://www.buymeacoffee.com/TheArchitectit>
