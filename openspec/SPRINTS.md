# Sprint dispatch guide

This is the agent-facing guide for active OpenSpec changes in this repository.
It says how a sprint is claimed, executed, audited and handed off. The work
queue and the truth live in each change's `tasks.md`; the route lives in its
`sprint-plan.md`.

## Alpha entry (2026-12-25)

The repository enters alpha from the merge commit `461c9ca`, whose parents are
the native main line `f077294` and the research line `1425ee1`; `f077294` is not
the merged head. The practical starting guide is
[`docs/ALPHA.md`](../docs/ALPHA.md).

Starting alpha does not ratify the proposed `local-inference-2026` P0–P6 plan.
Its first priority is defining and reviewing P0 evidence. No sprint, task or
D-LI decision is approved by this entry; the conservative default of an
undecided gate still applies.

Product inference is GPU-only on open GGUF weights; CPU work is the test phase
only (fixtures, prototypes, the independent oracle), with no CPU product
backend, serving mode or fallback. RAM and SSD staging within a run is allowed.
A same-cell P5.2 GPU qualification is mandatory before P6.1; the independent
stock P5.1a/b controls, a current same-cell nvdriver PASS, VFIO-only safety and
the hardware and driver HOLD are preserved unchanged.

The existing GPU workflow was relocated to
`ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`. It is inert, not safe to
dispatch, and not a product dependency. Sprint 04 and 05 describe a historical
provisioning outline; treat it as blocked work, not an active dispatch
instruction. Enabling or scheduling the workflow is a separate reviewed step.

Decided GPU priority, not execution approval: the [GPU plan](../docs/GPU-PLAN.md)
makes Rust `nvdriver` the lead engineering target under the unchanged userspace,
with the stock driver kept as the control. No D-4/D-5 or D-LI-05/07 decision
changes and no hardware step is approved. The alternate driver requires a
separate contract approval it does not have. Under D-REV-4 (below) a same-cell
nvdriver PASS is a hard requirement of every P5 qualification, in addition to the
stock P5.1a/b controls; execution stays blocked until the contract and hardware
are separately approved.

Driver source tracks the live upstream tip, not a frozen commit. The only pinned
value is the canonical URL `https://github.com/nvdriver/nvdriver.git`; upstream
HEAD is discovered symbolically on every run and there is no pin JSON.

## Active changes

| Change | Plan | State |
| --- | --- | --- |
| `alternate-driver-support` | [`changes/alternate-driver-support/sprint-plan.md`](changes/alternate-driver-support/sprint-plan.md) | active; Sprint 01 DONE on historical green evidence (`828b9cd`), current-head Rust gate `NOT_RUN` (toolchain/compiler risk); 02–06 blocked |
| `alpha-release-discipline` | [`changes/alpha-release-discipline/sprint-plan.md`](changes/alpha-release-discipline/sprint-plan.md) | active; offline release tooling only, not an authorized release |
| `evidence-governance-addenda` | [`changes/evidence-governance-addenda/tasks.md`](changes/evidence-governance-addenda/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active documentation; change #5 of release window #1, closed 2026-12-25. The release cut is DONE: tags `v0.1.0-alpha.1` (cadence) and `v0.1.0` (doc-version-01) are cut and pushed at the release commit `0feaba0753ccb52d0b001f899c73848c39e49f7a`. A release is REQUIRED before any further change package once the window reaches the cadence limit (O-REV-5); release windows #2 and #3 are closed by `v0.1.0-alpha.2` and `v0.1.0-alpha.3`, and window #4 was closed by `v0.1.0-alpha.4` (postcheck at HEAD: `count=1 latest=v0.1.0-alpha.4 next=v0.1.0-alpha.5`); windows #5 through #16 are closed by their tags (`v0.1.0-alpha.5`..`v0.1.0-alpha.16` — `alpha.13`-`alpha.16` were re-anchored at the 2026-12-27 history reconciliation, see `docs/releases/2026-12-26-windows-13-16.md`), so the window after `v0.1.0-alpha.16` is open under the standing cadence rule. Task 2.4 (this SPRINTS registration) is satisfied by this row, pending the post-commit audit tick; task 1.8 stays open pending the audit re-run (O-REV-2/5/6 are no longer named gaps: their ids and proof bindings land in `orev-ruling-bindings`) |
| `driver-offline-preflight` | [`changes/driver-offline-preflight/tasks.md`](changes/driver-offline-preflight/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; addendum implemented -- `src/driver/preflight.rs` (the `NvrtcSources` seam and `SystemNvrtcSources`), its call site in `src/cuda.rs`, and `tests/preflight.rs` (fail-closed doubles) and `tests/preflight_bin_test.rs` (process-boundary parity observation plus the two `#[ignore]`d real-toolkit positive tests); every cargo-driven task still open and cargo validation measured 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored) pending the audit tick |
| `nvrtc-pin-first-only` | [`changes/nvrtc-pin-first-only/tasks.md`](changes/nvrtc-pin-first-only/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the GAP-DRV-07 exit implemented on code -- first-only `RUSTILIO_NVRTC` pin in runtime `select` (`src/nvrtc_compat/mod.rs`), always-run seam tests in `src/nvrtc_compat/pin_policy_tests.rs`; every task open and cargo validation measured 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored) pending the audit tick |
| `cuda-loader-interposer-bound` | [`changes/cuda-loader-interposer-bound/tasks.md`](changes/cuda-loader-interposer-bound/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the GAP-DRV-09 exit implemented on code -- `# Bound` module docs and an always-run decision-table test in `src/cuda_soname.rs` bounding the global `dlopen` interposition to the exact unversioned `libcuda.so`; every task open and cargo validation measured 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored with the five `cuda_soname` tests ok; `cargo clippy --locked --features cuda` clean) pending the audit tick |
| `orev-ruling-bindings` | [`changes/orev-ruling-bindings/tasks.md`](changes/orev-ruling-bindings/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the three remaining O-REV ruling gaps closed as id assignments -- `gate-int-05`, `alpha-rel-03` and `chat-api-02` restate existing requirements verbatim with source markers on `tests/test_release.py` and `tests/local_chat_api.rs`; every task open, `gate-int-05` unproven (no executable surface) and cargo validation measured 2026-12-27 (`cargo test --locked --features cuda`: 93 passed/0 failed/2 ignored; the `chat-api-02` test measured under `--features local-chat-api`; `cargo clippy --locked --features cuda` clean) pending the audit tick |
| `review-wave2-corrections` | [`changes/review-wave2-corrections/tasks.md`](changes/review-wave2-corrections/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; applies the six findings of the post-`d76f2f7` review with no requirement delta -- two driver-doc corrections and one citation fix, a dated correction record, the `recovered()` strict boundary (`count > limit`) with a measured boundary test, and the `chat-api-02` acceptance-scenario asserts (measured 2026-12-27: the test passes under `cargo test --locked --features local-chat-api --test local_chat_api`); every task open |
| `external-audit-wave4-remediation` | [`changes/external-audit-wave4-remediation/tasks.md`](changes/external-audit-wave4-remediation/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; implements the external audit's safety and supply-chain findings with no requirement delta -- verified-handle artifact continuity plus a replacement-inode test (AUD-03), Linux-only compilation with a named `compile_error!` and an allocation-free `interposed_open` (AUD-07/AUD-12), and the `libloading` pin (AUD-10); Containerfile hash pinning `NOT_RUN` (needs the real artifacts) and MSRV stays GAP-DRV-06's question; every Rust row awaits its measured evidence (builds measured green 2026-12-27); every task open |
| `external-audit-wave3-corrections` | [`changes/external-audit-wave3-corrections/tasks.md`](changes/external-audit-wave3-corrections/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; applies the three gate/config defects of the external audit at `4a0b1b5` with no requirement delta -- the overlay-present scenario for the product-plan validator (AUD-04), the flagless portable `PREVENT-DRV-004` pattern with a compile-every-enabled-rule prevention test (AUD-05), and a path-scoped `.gitleaks.toml` allowlist (AUD-06, tool run `NOT_RUN`: not installed); PR #4 untouched; every task open |
| `validator-conformance-corrections` | [`changes/validator-conformance-corrections/tasks.md`](changes/validator-conformance-corrections/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; structural conformance to the pinned openspec 1.14.3 strict validator with no requirement delta -- closure rows into requirement blocks (39 warnings), examples into scenarios (34), size findings (3 hard / 21 soft), four archive-refused operation dispositions, and the pinned-validator evidence rule; registered 2026-12-27 at the measured 20/43 baseline (63 items); every task open |
| `device-parity-window-2026-12-26` | [`changes/device-parity-window-2026-12-26/tasks.md`](changes/device-parity-window-2026-12-26/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the first supervised fixture-parity window recorded in `docs/BENCH.md` (A16 stock lane fixture gate PASS, 14 deltas at 0.0e0, the prepared-logit fixtures and the NVRTC compile-success paths; nvdriver lane NOT_RUN; the tracked 2026-12-24 out-of-envelope history record is not displaced), the owner ruling of 2026-12-26 amending the `device-qualification` envelope into qualification vs supervised fixture-parity classes, and `docs/BENCH.md` as the growing per-cell/per-lane bench surface; every task ticked only by the post-commit audit |
| `external-pr4-integration` | [`changes/external-pr4-integration/tasks.md`](changes/external-pr4-integration/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the credit-preserving landing of PR #4 (`ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f`, merged at `19e8f13` with a re-lay restoring the verified-read chain over the superseded hunks and a claims-fix adjudicating the issue #3 design internals), plus the fmt-debt addendum for the over-width multi-arg asserts; the Q5_0 fixture hardening is a named follow-up (size cap; the builds-paused question measured green 2026-12-27); every task ticked only by the post-commit audit |

## Proposed planning-only changes

The entries below are proposals. They are not in the active queue, authorize no
implementation, hardware, model run, download, CI dispatch or commit, and must
not be claimed or executed.

| Change | Plan | State |
| --- | --- | --- |
| `local-inference-2026` | [`changes/local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) | proposed; planning only; not started |
| `product-measurement` | [`changes/product-measurement/sprint-plan.md`](changes/product-measurement/sprint-plan.md) | proposed; planning only; docs-only P3 child of `local-inference-2026`; registered 2026-12-27 with requirement ids `product-measurement-01..04` and closure rows; 15 task boxes open, and no implementation, path, cell or measured result exists (the minimum sample floor stays BLOCKED: architect input); not in the active queue |
| `recover-cpu-verification` | [`changes/recover-cpu-verification/sprint-plan.md`](changes/recover-cpu-verification/sprint-plan.md) | proposed; planning only; not started |
| `recover-packed-dense` | [`changes/recover-packed-dense/sprint-plan.md`](changes/recover-packed-dense/sprint-plan.md) | proposed; planning only; not started |

## Registered packages outside the active queue

The packages below are registered so the guide names them; they are not in the
active queue. Listing a package here authorizes no implementation, hardware,
model run, download, CI dispatch or commit; each row states only the disposition
that exists today. The 2026-12-25 re-documentation wave that names these
packages is owned by the active change `evidence-governance-addenda`, registered
in the Active changes table above.

The 2026-12-27 registration wave adds the inkling2 legacy packages with their
recorded ids; it changes no task box and authorizes no implementation.

| Package | Plan | Disposition |
| --- | --- | --- |
| `inkling2-coda-continuation` | [`changes/inkling2-coda-continuation/tasks.md`](changes/inkling2-coda-continuation/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layer-19 coda slice (`src/inkling2/coda_entry.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-coda-continuation-01`; independent review and exact source-tree gates open (task 1.3); not active dispatch |
| `inkling2-coda-entry` | [`changes/inkling2-coda-entry/tasks.md`](changes/inkling2-coda-entry/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layer-18 coda slice (`src/inkling2/coda_entry.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-coda-entry-01`; independent review and exact-tree acceptance gates open (task 1.3); not active dispatch |
| `inkling2-coda-exit` | [`changes/inkling2-coda-exit/tasks.md`](changes/inkling2-coda-exit/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layer-23 coda-exit slice (`src/inkling2/coda_entry.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-coda-exit-01`; independent review and isolated/cumulative gates open (task 1.3); not active dispatch |
| `inkling2-coda-head-link` | [`changes/inkling2-coda-head-link/tasks.md`](changes/inkling2-coda-head-link/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline coda/head stage-and-commit slice (`src/inkling2/coda_entry.rs`, `src/inkling2/output_head.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-coda-head-link-01`; independent review and exact gates open (task 1.3); not active dispatch |
| `inkling2-coda-q8` | [`changes/inkling2-coda-q8/tasks.md`](changes/inkling2-coda-q8/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layer-20 Q8_0 coda slice (`src/inkling2/coda_entry.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-coda-q8-01`; independent review and isolated/cumulative gates open (task 1.3); not active dispatch |
| `inkling2-coda-tail-static` | [`changes/inkling2-coda-tail-static/tasks.md`](changes/inkling2-coda-tail-static/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline static layers-21/22 coda pair (`src/inkling2/coda_entry.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-coda-tail-static-01`; independent review and exact gates open (task 1.3); not active dispatch |
| `inkling2-first-core-global` | [`changes/inkling2-first-core-global/tasks.md`](changes/inkling2-first-core-global/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layer-11 global core slice (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-first-core-global-01`; exact cumulative tree, guarded import and real range proof open (task 4); not active dispatch |
| `inkling2-first-core-static` | [`changes/inkling2-first-core-static/tasks.md`](changes/inkling2-first-core-static/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layers-7..10 static core slice (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-first-core-static-01`; local suite and cumulative package import open (task 4); not active dispatch |
| `inkling2-first-core-visit` | [`changes/inkling2-first-core-visit/tasks.md`](changes/inkling2-first-core-visit/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline layer-6 first loop visit (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-first-core-visit-01`; every task box is checked but no promotion review record exists; not active dispatch |
| `inkling2-first-pass-completion` | [`changes/inkling2-first-pass-completion/tasks.md`](changes/inkling2-first-pass-completion/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; two boxes open) | offline layer-17 final first-pass global slice (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-first-pass-completion-01`; fresh provider evidence and the full suite/archive import open; not active dispatch |
| `inkling2-first-swa` | [`changes/inkling2-first-swa/tasks.md`](changes/inkling2-first-swa/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline layer-zero static SWA slice (`src/inkling2/swa.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with ids `inkling2-first-swa-01` and `inkling2-first-swa-02`; every task box is checked but no promotion review record exists; not active dispatch |
| `inkling2-full-output-head` | [`changes/inkling2-full-output-head/tasks.md`](changes/inkling2-full-output-head/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline full unpadded head (`src/inkling2/output_head.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-full-output-head-01`; review and exact-tree acceptance gates open (task 1.3); not active dispatch |
| `inkling2-global-prelude` | [`changes/inkling2-global-prelude/tasks.md`](changes/inkling2-global-prelude/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline six-layer prelude with global layer five (`src/inkling2/layer_zero.rs`) committed at HEAD, with the raw key-convolution deviation reported in `docs/inkling2-global-prelude.md`; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with ids `inkling2-global-prelude-01` and `inkling2-global-prelude-02`; not active dispatch |
| `inkling2-layer-zero` | [`changes/inkling2-layer-zero/tasks.md`](changes/inkling2-layer-zero/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline physical layer zero (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with ids `inkling2-layer-zero-01` and `inkling2-layer-zero-02`; every task box is checked but no promotion review record exists; not active dispatch |
| `inkling2-packed-moe` | [`changes/inkling2-packed-moe/tasks.md`](changes/inkling2-packed-moe/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline NVFP4 indexing and routed-expert transform (`src/gguf.rs`, `src/inkling2.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with ids `inkling2-packed-moe-01` and `inkling2-packed-moe-02`; not active dispatch |
| `inkling2-raw-tokenizer` | [`changes/inkling2-raw-tokenizer/tasks.md`](changes/inkling2-raw-tokenizer/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; five boxes open) | the raw codec (`src/inkling2_tokenizer.rs`), opt-in provider test and replay scripts exist at HEAD and the package state note records the measured inventory; registered 2026-12-27 with ids `inkling2-raw-tokenizer-01..03`; promotion-stage independent QA review and the guarded authenticated import open (tasks 5-6); not active dispatch |
| `inkling2-repeat-entry-controller` | [`changes/inkling2-repeat-entry-controller/tasks.md`](changes/inkling2-repeat-entry-controller/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline stateless repeat-entry controllers (`src/inkling2/repeat_entry.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-repeat-entry-controller-01`; complete repeated-layer execution stays outside this cut; not active dispatch |
| `inkling2-sampled-output-head` | [`changes/inkling2-sampled-output-head/tasks.md`](changes/inkling2-sampled-output-head/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline output-depth mix and sampled logits (`src/inkling2/output_head.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-sampled-output-head-01`; independent review and exact-tree gates open (task 1.3); not active dispatch |
| `inkling2-second-core-block-boundary` | [`changes/inkling2-second-core-block-boundary/tasks.md`](changes/inkling2-second-core-block-boundary/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; one box open) | offline layers-12..16 second block boundary (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with id `inkling2-second-core-block-boundary-01`; exact cumulative import and local/real range gates open; not active dispatch |
| `inkling2-static-prelude` | [`changes/inkling2-static-prelude/tasks.md`](changes/inkling2-static-prelude/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; no box open) | offline physical layers 0-4 static prelude (`src/inkling2/layer_zero.rs`) committed at HEAD; the pinned-range integration test is `#[ignore]`; registered 2026-12-27 with ids `inkling2-static-prelude-01` and `inkling2-static-prelude-02`; not active dispatch |
| `inkling2-text-chat-prompt` | [`changes/inkling2-text-chat-prompt/tasks.md`](changes/inkling2-text-chat-prompt/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; three boxes open) | typed no-tools prompt renderer (`src/inkling2_text_chat.rs`) committed at HEAD with an ignored pinned-provider test; registered 2026-12-27 with ids `inkling2-text-chat-prompt-01..03`; independent review seal, the clean-tree candidate gate and the hash/rollback record open (tasks 1.3, 2.3-2.4); not active dispatch |
| `inkling2-text-output-dialect` | [`changes/inkling2-text-output-dialect/tasks.md`](changes/inkling2-text-output-dialect/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`; three boxes open) | typed per-token text/reasoning stream (`src/inkling2_text_output.rs`) committed at HEAD with ignored pinned-ID tests; registered 2026-12-27 with ids `inkling2-text-output-dialect-01` and `inkling2-text-output-dialect-02`; independent review, clean-tree checks and the gate/hash record open (tasks 3-4); not active dispatch |
| `nvrtc-generation-selection` | [`changes/nvrtc-generation-selection/sprint-plan.md`](changes/nvrtc-generation-selection/sprint-plan.md) | implemented; offline code and unit tests committed at HEAD and pending independent audit. Its committed QA record documents a device cell, but that cell is out-of-envelope bare-metal history, so the device result is proven only as labelled history and supports no envelope-gated claim. Its task boxes stay OPEN because the device-exercise tasks need an in-envelope run and a docs wave never ticks them — the post-commit audit owns every tick |
| `strata-parity-baseline` | [`changes/strata-parity-baseline/tasks.md`](changes/strata-parity-baseline/tasks.md) (no `sprint-plan.md`; only an ordering note under `sprints/`) | documentation programme, not dispatched; two boxes are checked as committed history (release pin, product inventory) and four remain open; status unresolved — BLOCKED: architect input (see evidence-governance-addenda) on whether it is superseded by the `local-inference-2026` parity ledger |
| `qwen36-anthropic-local-messages` | [`changes/qwen36-anthropic-local-messages/tasks.md`](changes/qwen36-anthropic-local-messages/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-attention-recurrence` | [`changes/qwen36-attention-recurrence/tasks.md`](changes/qwen36-attention-recurrence/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-chat-continuation` | [`changes/qwen36-chat-continuation/tasks.md`](changes/qwen36-chat-continuation/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-decoder-block` | [`changes/qwen36-decoder-block/tasks.md`](changes/qwen36-decoder-block/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-file-backed` | [`changes/qwen36-file-backed/tasks.md`](changes/qwen36-file-backed/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-four-block-stack` | [`changes/qwen36-four-block-stack/tasks.md`](changes/qwen36-four-block-stack/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-gguf-foundation` | [`changes/qwen36-gguf-foundation/tasks.md`](changes/qwen36-gguf-foundation/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-greedy-generation` | [`changes/qwen36-greedy-generation/tasks.md`](changes/qwen36-greedy-generation/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-local-chat-api` | [`changes/qwen36-local-chat-api/tasks.md`](changes/qwen36-local-chat-api/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-local-chat-stream` | [`changes/qwen36-local-chat-stream/tasks.md`](changes/qwen36-local-chat-stream/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-packed-text-chat` | [`changes/qwen36-packed-text-chat/tasks.md`](changes/qwen36-packed-text-chat/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-standard-sdk-interop` | [`changes/qwen36-standard-sdk-interop/tasks.md`](changes/qwen36-standard-sdk-interop/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-streamed-base` | [`changes/qwen36-streamed-base/tasks.md`](changes/qwen36-streamed-base/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `qwen36-vocabulary-head` | [`changes/qwen36-vocabulary-head/tasks.md`](changes/qwen36-vocabulary-head/tasks.md) | documentation workstream; not active dispatch; no `sprint-plan.md`; see its `tasks.md` |
| `session-resident-activations` | [`changes/session-resident-activations/tasks.md`](changes/session-resident-activations/tasks.md) | offline work done; hardware exit `NOT_RUN` on the hardware hold |

## Roles

- **Writer agent** — executes one sprint, runs the gates at the head it will
  hand off, and writes the evidence note; it never ticks a task box.
- **Auditor** — a different session. It re-runs the gates, reads the artifacts
  (not the writer's reasoning), and returns `PASS`, `PASS WITH FINDINGS`, or
  `FAIL` with file:line findings; it does not tick either.
- **Lead** — reconciles findings, decides, and is the only role that commits and
  pushes.
- **Post-commit audit** — the independent automatic audit owns every task tick,
  after the commit lands. No writer, reviewer or lead ticks a box.

The writer is never the only validator. A sprint with no independent audit is
not done.

## Rules

1. **One checkout per session**. [Claim one slice](COLLABORATION.md) from
   `origin/main`; integrate only to `main`. Keep the live event log separate.
   Each person or session owns its checkout, claim, writable Rustup and Cargo
   home, explicit `NVDRIVER_SOURCE` clean clone and target directory; never
   share them.
2. **Device work is bare metal on the approved machine that owns exactly one
   GPU.** Stock baselines, experiments and lane runs execute on the approved
   device host named by the GPU-host policy ([`GPU-HOSTS.md`](../docs/GPU-HOSTS.md)):
   the run is an engine process started from a tracked procedure and nothing
   else on the machine changes. **No container, VM or passthrough guest is a
   run target** (an earlier VFIO-only draft is retired; the guest path is
   future work only and is not built toward). Before a window, require a
   verified watchdog, switched PDU, restart alerts, and a named owner with
   window and recovery authority. **No driver install, module load, service
   restart or device reset** occurs outside that approved window — never on a
   development workstation, CI host or shared host.
3. **Fail closed.** An explicit CUDA request never falls back to CPU. Never
   weaken, retry or skip a gate to get green.
4. **Evidence labels.** Every nontrivial claim is inspected / measured /
   inferred / unverified, with the path or command. A document is not a
   completion claim.
5. **Run gates at the head you push.** A green run on an earlier commit is
   stale. A red gate is a result.
6. **One diff per state change.** Marking a task and its evidence land together.
7. **Stop conditions are mandatory.** Hitting one is a recorded outcome, not a
   reason to improvise.
8. **Driver source is live.** Every nvdriver task, including review or audit,
   starts with `python3 -B scripts/check-nvdriver.py`, which fast-forwards a
   dedicated clone to the canonical tip, validates it, and prints
   `PASS nvdriver <branch> <sha> up to date` or
   `PASS nvdriver <branch> <sha> advanced from <previous-sha>`; neither line
   contains a source path. Before relying on a prior claim, run
   `python3 -B scripts/check-nvdriver.py --expect <prior-claim-sha>`. Before
   every qualification, evidence write or handoff, run the same command with
   `--expect <run-start-sha>` (it implies `--verify-only`). There is no
   once-only review exception. Drift invalidates the current claim: refresh,
   record a new run-start SHA, and repeat the affected review or qualification;
   cite old results only as exact-SHA history. The source is `--source PATH`,
   otherwise `$NVDRIVER_SOURCE`, then `~/nvdriver`. Exit 0 is the only green
   result; 1 is FAIL and 2 is NOT_RUN. There is no force or bypass flag; do not
   reintroduce a fixed pin file.
9. **Tracked gate inputs, no waivers.** The gate inputs are tracked in this
   repository: `.guardrails/scope.json`, `openspec/gate-config.json` and
   `.guardrails/spec-dispositions.json`. `.devgate/` holds only untracked
   optional local tools, never a required gate input; an absent overlay is a
   `NOT_RUN` row, never a pass and never a blocker to sprint done, so a clean
   clone can satisfy the definition of done. A missing
   `secret-allowlist.json` is not a prerequisite. When a required tool is
   absent, its gate is `NOT_RUN` with a named blocker, never PASS and never a
   waiver. The OpenSpec CLI and the Rust gates still apply and must run.

   The DevGate advisory overlay `openspec/gate-config.json` is **advisory**
   (`"default_mode": "advisory"`) and grants no waiver. Its empty `specs` map
   beside this no-waivers rule means nothing is waived, not that everything is:
   an advisory default cannot turn a failing or missing gate into a pass. The
   enforceable suite is the 30 AIGGP gates recorded in
   [`ops/ci/GATES.md`](../ops/ci/GATES.md).
10. **Before every rebuild, one wrapped run.** Follow the authoritative
    [Before every rebuild](../CONTRIBUTING.md#before-every-rebuild) section:
    `python3 -B scripts/rebuild.py -- COMMAND` wraps the whole command,
    including `cargo test --locked` and `bash scripts/check-local.sh` (which
    wraps the cargo sequence itself). It requires the latest canonical nvdriver
    tip on the explicit per-session `NVDRIVER_SOURCE` clone and the latest
    official stable Rust (`rustup update stable --no-self-update`, the live
    manifest, actual `rustc -Vv`, `cargo -Vv`, `rustfmt`, Clippy) at run start
    and re-verifies both after the command. No permanent pin, no stale or
    offline fallback; the wrapper sets `RUST_VERSION`, rustc `RUST_COMMIT`,
    Cargo's distinct `CARGO_COMMIT` and a unique `CARGO_TARGET_DIR`. CI uses the
    exact preinstalled current toolchain
    and installs nothing; CI is wired but unenrolled and unproven. A source
    check never installs or loads the driver, and a historical replay is not
    current evidence.

## How to claim a sprint

1. Read the change's `tasks.md`, `sprint-plan.md`, any linked sprint brief and
   the capability specs. For driver research only, also read the historical
   context in `docs/research/alternate-driver-support/README.md`.
2. Check the sprint's entry criteria. If a blocker is real (hardware, image,
   owner decision), report `BLOCKED` with the named blocker; do not invent
   access.
3. Create the sprint branch.
4. Execute the brief's steps. Record exact commands and outputs as you go.
5. Run the local gate (see the change's `tasks.md` for the command block) at the
   head you will hand off.
6. Write the evidence note under `docs/qa/`; update `tasks.md` and the
   disposition ledger in the same diff. Do not tick a task box; the post-commit
   audit owns every tick.
7. Dispatch an independent audit (fresh session) with the artifacts and the
   commands to re-run.
8. Hand the audit verdict to the lead. The lead commits and pushes.

## Definition of done for a sprint

- Every task in the sprint is either checked with its evidence or explicitly
  left open with a named blocker.
- The local gate defined by tracked inputs is green at the handed-off head, or a
  pre-existing failure is identified as such with evidence. The tracked gate
  inputs are `.guardrails/scope.json`, `openspec/gate-config.json` and
  `.guardrails/spec-dispositions.json`. The OpenSpec CLI and the Rust gates still
  apply and must run; their results are recorded at the handed-off head. A clean
  clone, with no untracked overlay, satisfies this.
- A `.devgate/` overlay run — for example
  `spec_traceability.py --require-dispositions` — is an optional local extra and
  never a required gate input. When the overlay is present and runs, record its
  result; when it is absent, record that row as `NOT_RUN` with the named blocker.
  Absence is never a pass and never blocks done.
- The independent audit returned `PASS` or its findings were fixed and
  re-verified.
- No unqualified support claim exists anywhere in the diff.

## Owner decisions

| ID | Decision | Default | Blocks |
| --- | --- | --- | --- |
| D-4 | Owner and expiry of the hardware `NOT_RUN` row | anonymous → gate debt | Sprint 02/03 |
| D-5 | Promote the nvdriver lane to blocking, and on which green run | advisory | Sprint 06 |
| D-6 | Archive the change after research, or keep active until a lane exists | keep active | Sprint 06 |
| D-7 | Add a gap inventory so the advisory gap scan speaks | no; honest "unknown scope" | optional |

## Review addenda (2026-12-25)

A 2026-12-25 full-tree review produced architect decisions and owner rulings that
bind later work. They are recorded here so no package restates a superseded rule.
Sensitive operational detail for these items stays in infra-info or the
gitignored local `infra-info/` drop, never in this tree.

Architect decisions:

- **D-REV-1** — All sensitive operational data (hostnames, machine topology,
  serials, private paths) goes to infra-info and/or the gitignored local
  `infra-info/` drop. The tracked tree carries only sanitized text, and tracked
  filenames carry no hostname.
- **D-REV-2** — Test doubles are permitted only to prove fail-closed, refusal,
  negative or error-boundary behavior. No success, parity, throughput, quality or
  acceptance claim may rest on a double; every other mock, fake, stub or fixture
  double is scheduled for removal or replacement.
- **D-REV-3** — Pascal GP102 is the research-control cell (G2); the 16 GiB Ada
  card is the product-qualification cell. These are two separate gates and are
  never cross-credited.
- **D-REV-4** — A same-cell nvdriver PASS is a hard requirement of every P5
  qualification, in addition to — never replacing — the stock P5.1a/b controls.
  Any text that calls the alternate driver "never a dependency of P5" is
  superseded. Execution stays blocked until the alternate-driver contract and
  hardware are separately approved.

Owner rulings (engineering owner, 2026-12-25):

- **O-REV-1** — Second-graph split: P5.2 owns device-path second-graph
  qualification; P6.2a owns its own release-envelope GPU product-path
  second-graph qualification against the independent CPU oracle. The CPU side is
  test infrastructure only, never a product backend or fallback. Each records
  its own evidence and neither cross-credits the other. With no device claim,
  the P5.2 row stays `NOT_RUN`.
- **O-REV-2** — The definition of done counts tracked gate inputs only. A
  `.devgate/` overlay run is an optional local extra; its absence is a `NOT_RUN`
  row, never a pass and never a blocker to done.
- **O-REV-3** — Docs-only P3.2 exercises use labelled nameplate-plus-margin
  inputs and may never claim observed capacity. "Observed, not nameplate" binds
  real measurement cells.
- **O-REV-4** — The evidence-class vocabulary is exactly measured / inspected /
  inferred / unverified. `NOT_RUN` is a gate disposition, never an evidence class.
- **O-REV-5** — The release cadence limit blocks in every mode, including
  candidate mode. An over-limit batch is refused, not warned.
- **O-REV-6** — Token-budget conflict behavior follows the code: a conflicting
  `max_completion_tokens` / `max_tokens` pair is rejected.
- **O-REV-7** (settles X-01) — Requirement id convention: new ids follow the
  recorded D-1 scheme (one prefix per the change slug, two-digit index), as the
  2026-12-27 registration pass applied it. The legacy hand-clipped ids
  (`drv-sel`, `drv-pf`, `drv-lane`, `td`, `ev-env`, `gate-wire`, `ops-sha`,
  `p5-nv`, `gpu-cell`, `nvrtc-sel`, `gate-int`, …) stay grandfathered and are
  not renamed. Owner ruling 2026-12-27. X-02 (D-REV-2 scope) remains open.
- **O-REV-8** (settles X-02) — D-REV-2 is strict and tree-wide: every
  success-yielding test double goes. Legacy suites (inkling2, qwen36) are
  reworked so doubles inject failures, refusals and error boundaries only;
  parsing and behavior coverage moves to real seams or input fixtures. No
  acceptance, parity or measurement claim may rest on a double anywhere.
  Owner ruling 2026-12-27.
- **O-REV-9** (device cells and measurement authorization, 2026-12-27) — The
  two cells of D-REV-3 are approved for measurement work. The product-
  qualification cell is the 16 GiB Ada card (GeForce RTX 4080 SUPER class,
  driver 580.196.07, CUDA toolkits 12.4 and 13.x with both `libnvrtc`
  generations present). The research-control cell (G2) is the Pascal GP102
  (GeForce GTX 1080 Ti class, driver 580.196.11). Stock-driver measurements
  and real-toolkit tests are authorized on these cells; every evidence record
  names its cell class and this ruling and carries no host identifier
  (ev-env-02/04). The cells are never cross-credited (D-REV-3). The
  alternate-driver (nvdriver) execution stays a supervised bring-up window:
  loading the alternate kernel module mutates the host, which the
  no-host-mutation rule (drv-sel-06) forbids in automated work, and the
  alternate-driver contract approval belongs to that supervised window.
  Publishing any upstream issue or pull request still requires explicit user
  approval (standing rule).
- **O-REV-10** (preferred model source, 2026-12-27) — Atomic Chat (the public
  catalog at `huggingface.co/AtomicChat`) is the preferred and default source
  for ALL model assets: family quants, sidecar files (vision projectors) and
  calibration corpora. A different source needs a recorded reason in the
  portfolio manifest row. Acquisition follows the pinned pattern — size and
  whole-file SHA-256 declared before transfer, verified on arrival (the
  `fetch-smollm2.py` pattern) — and D-LI-03's first-measurement semantics
  establish identity on arrival. Upstream model and family names are cited as
  public artifact names; fine-tune label variants stay out of evidence records
  (D-REV-1). Owner ruling 2026-12-27.
- **O-REV-11** (early-testing GPU cell, 2026-12-27) — The GA107M laptop cell
  (NVIDIA GeForce RTX 3050 Ti Laptop GPU, 4096 MiB VRAM, driver 620.85.02,
  CUDA toolkit 13.5.79) is approved as the **early-testing GPU cell** — a third
  cell class alongside the 16 GiB Ada product-qualification cell (O-REV-9) and
  the Pascal GP102 research-control cell (G2, D-REV-3). The cells are never
  cross-credited. Owner intent on file: "a laptop we can use for additional GPU
  testing, and in fact it might be a better device to use for early testing".
  Authorized on this cell: stock-driver measurement, fixture kernels, real-
  toolkit NVRTC tests, and engine bring-up work. NOT authorized: alternate-
  driver loading (no host mutation, drv-sel-06), any P5 qualification claim
  (that stays on the Ada cell under a supervised window), and any capacity or
  fit claim beyond this cell's own measurements. Evidence records use the
  host-class label "the GA107M early-testing cell" (D-REV-1).
- **O-REV-12** (standard support class, 2026-12-27) — The GA107M-class laptop
  GPU (the GeForce RTX 3050 Ti Laptop / 4 GiB class of entry NVIDIA laptop
  graphics, the class in wide global use) is adopted as a **standard support
  class** of the engine, on the owner's rationale: "likely a lot of this class
  laptops in use globally". The engine's beyond-card design is the main fit for
  this class — an 8 GB-class model on a 4 GB card is the mainstream case, not
  the edge case. Consequences, all forward-looking and none a claim:
  the workload contracts gain a standard-laptop class (small owned families:
  M-13 Qwen3.8 2B, the compact decoders when sourced, the IQ2/IQ3 builds) with
  its own envelope and cells; the measurement lanes record the class as
  `GA107M standard-laptop` cell labels; and the README may claim standard-
  laptop support only after this class's own measurements exist (no fit, speed
  or support claim ahead of measurement — the standing rule). The class joins
  the cell taxonomy beside the Ada qualification cell, the Pascal G2 control
  cell and the GA107M early-testing cell (O-REV-9/11, D-REV-3); cells are never
  cross-credited.

## Starting a new active change

Create `openspec/changes/<change>/` with proposal, design, tasks, traceability,
spec deltas and a sprint plan; add it to the table above; keep the work queue in
`tasks.md`. Do not add requirement IDs without a marker or a disposition — the
traceability gate will report it as unhandled.
