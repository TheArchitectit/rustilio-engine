# Documentation map

This is the index for the alpha merge `461c9ca`. [`../README.md`](../README.md) is the front page; [`ALPHA.md`](ALPHA.md) is the alpha contract and evidence rules. Links describe the current tree; `review-2026/` and dated `qa/` notes are evidence snapshots.

`461c9ca` merges the native baseline `f077294` and the research line `1425ee1`. The default path needs no GPU or downloaded model: `cargo test --locked` and the three CPU fixtures. Accepted evidence is a set of narrow pinned CPU slices; full-pack loading, long context and serving remain open. The original `review-2026/` audit used `188dfde`. Later notes, including the PR recovery map, identify their own revisions. Proposed GPU sequencing is in the [GPU plan](GPU-PLAN.md): Rust `nvdriver` as lead engineering target under the stock control, tracked at live upstream rather than a frozen commit, not a default and not an approved run.

## Start with the question you have

| If you want to... | Read first | Then |
| --- | --- | --- |
| Know what has been shown | [ALPHA](ALPHA.md) | [parity baseline](parity/strata-v0.2.38.md) |
| Change the engine | [CONTRIBUTING](../CONTRIBUTING.md) | [SPRINTS](../openspec/SPRINTS.md), [architecture](architecture.md) |
| Follow the design argument | [architecture](architecture.md) | [platform charter](review-2026/platform-charter.md), [local models](review-2026/local-models.md) |
| Check a proof | [native index](inkling2-native-index.md), [Qwen3.6](qwen36-greedy.md), [SmolLM2](smollm2.md) | [QA notes](qa/) |
| Review the plan | [review index](review-2026/README.md) | [gap register](review-2026/gaps.md), [umbrella proposal](../openspec/changes/local-inference-2026/proposal.md) |
| Look up a possible future model | [model candidates](MODEL-CANDIDATES.md) | [local inference plan](../openspec/changes/local-inference-2026/sprint-plan.md) (D-LI-02) |
| Ship an alpha release | [release guide](RELEASING.md) | [CONTRIBUTING](../CONTRIBUTING.md), [SPRINTS](../openspec/SPRINTS.md) |
| Understand the PR salvage | [PR recovery map](review-2026/pr-recovery.md) | [recover-cpu-verification](../openspec/changes/recover-cpu-verification/proposal.md), [recover-packed-dense](../openspec/changes/recover-packed-dense/proposal.md) |
| Install on Arch or CachyOS | [Arch installation](INSTALL-ARCH.md) | [GPU plan](GPU-PLAN.md) |
| Work on the alternate driver | [research index](research/alternate-driver-support/README.md) | the five numbered notes |

## Rules and architecture

- [`ALPHA.md`](ALPHA.md) — alpha entry, first milestone, evidence and privacy rules.
- [`../CONTRIBUTING.md`](../CONTRIBUTING.md) — failing test, evidence and independent review.
- [`RELEASING.md`](RELEASING.md) — the local release-cadence gate and tagging procedure: first-parent counting, the two exclusions, contiguous alpha tags, the README release note and the read-only candidate preview.
- [`INSTALL-ENGINE.md`](INSTALL-ENGINE.md) — install the engine as a versioned binary with a managed user service, its JSON settings file (`context`, `max_new`, `kv_type`), and the commands to run and upgrade it.
- [`../openspec/SPRINTS.md`](../openspec/SPRINTS.md) — active queue, roles and definition of done.
- [`claude-code.md`](claude-code.md) — maintainer pre-handoff check; the default path is the CPU test path only (`cargo test --locked` and the three integer fixtures) — never a CPU product backend, serving mode or fallback. Product inference is GPU-only on open GGUF.
- [`testing/LIVE-LANE.md`](testing/LIVE-LANE.md) — the direct-inference live lane: marker and manifest join, fail-closed pin/grant/budget core, and the activation threshold. Every row is opt-in and `HOLD`; no live row is qualified.
- [`architecture.md`](architecture.md) — request loop, backends, adapters and the engine boundary.
- [`review-2026/platform-charter.md`](review-2026/platform-charter.md), [`local-models.md`](review-2026/local-models.md) and [`engine-comparison.md`](review-2026/engine-comparison.md) — scope, owned portfolio and landscape; design input, not a verdict.
- [`parity/strata-v0.2.38.md`](parity/strata-v0.2.38.md) — product parity inventory; each row is a workstream, and the adjacent TSV is a feed inventory, not a support list.

## Evidence

- [`inkling2-native-index.md`](inkling2-native-index.md) — native pack index and bounded readers; the other `inkling2-*.md` notes cover operator slices.
- [`qwen36-greedy.md`](qwen36-greedy.md), [`qwen36-gguf.md`](qwen36-gguf.md), [`qwen36-chat.md`](qwen36-chat.md) and [`qwen36-chat-continuation.md`](qwen36-chat-continuation.md) — pinned Qwen3.6 CPU slices: GGUF ranges, greedy continuation and chat.
- [`qwen36-local-stream.md`](qwen36-local-stream.md), [`qwen36-local-api.md`](qwen36-local-api.md), [`qwen36-local-anthropic.md`](qwen36-local-anthropic.md) and [`qwen36-local-sdk.md`](qwen36-local-sdk.md) — loopback API, Anthropic text and official clients.
- [`qwen36-memory.md`](qwen36-memory.md) — indexed memory plan and bounded file-backed CPU prefix.
- [`smollm2.md`](smollm2.md) — SmolLM2 135M short completion against an independent FP32 oracle.
- [`qa/`](qa/) — dated QA notes at the revision they name, not a status page.
- [`qa/2026-12-30-aiggp-gates-debt.md`](qa/2026-12-30-aiggp-gates-debt.md) — named red AIGGP rows and owners at the PT-0026 window: the standing gate rows and the completion-audit `TEST-MISSING` debt are recorded here, not counted green.

## Plans, review and research

- [`../openspec/changes/local-inference-2026/`](../openspec/changes/local-inference-2026/) — proposed umbrella plan and P0-P6 children. Planning only.
- [`../openspec/changes/product-efficiency/`](../openspec/changes/product-efficiency/) — proposed P4 package; its [`residency-policy` spec](../openspec/changes/product-efficiency/specs/residency-policy/spec.md) is the 88-byte cross-page example in CONTRIBUTING.
- [`../openspec/changes/recover-cpu-verification/proposal.md`](../openspec/changes/recover-cpu-verification/proposal.md) and [`../openspec/changes/recover-packed-dense/proposal.md`](../openspec/changes/recover-packed-dense/proposal.md) — proposed recovery of verifier evidence and packed-dense replay.
- [`review-2026/README.md`](review-2026/README.md), [`gaps.md`](review-2026/gaps.md), [`audit/`](review-2026/audit/) and [`snapshots/`](review-2026/snapshots/) — review index, ranked gaps, baseline audits and source snapshots; read the scope note.
- [`review-2026/g1-platform-review.md`](review-2026/g1-platform-review.md) -- G1 current-upstream compatibility review under its own review identity (a label, not a pin); review only, no transfer.
- [`research/alternate-driver-support/README.md`](research/alternate-driver-support/README.md) — question, bottom line and non-claims; the five numbered notes follow it.
- [`GPU-PLAN.md`](GPU-PLAN.md) — proposed lead GPU sequencing for Rust `nvdriver`; live-upstream check via `../scripts/check-nvdriver.py` (no fixed pin), historical citations at an exact snapshot, priority only, no hardware or approval.
- [`GPU-TEST-PROCEDURE.md`](GPU-TEST-PROCEDURE.md) — the acceptance GPU battery: one run class (supervised fixture-parity device-lane check), one designated GPU, the executed rows, the evidence format and the NOT_RUN discipline; runs via `../scripts/run-gpu-tests.sh`. No qualification, model-workload or unattended row.
- [`MODEL-CANDIDATES.md`](MODEL-CANDIDATES.md) — register of open-GGUF models prepped as possible future graphs, recorded against D-LI-02. Candidates only: no support, fit, quality or performance claim, and no work authorization. Carries the Apache 2.0 licence, a research-only request and a third-party conversion-fidelity warning.
- [`MODEL-GOALS.md`](MODEL-GOALS.md) — the target model, the tiny MoE candidates and current status against them, with diagrams. Dated; no support or fit claim.

## Conventions

- A QA note is dated and tied to a revision; it is not edited when code moves.
- Label every nontrivial claim inspected, measured, inferred or unverified, with the command or path. `NOT_RUN` names its blocker.
- Proposed and active are different; see [`../openspec/SPRINTS.md`](../openspec/SPRINTS.md) and each `tasks.md`.
- Alpha entry approves no sprint, task or P1-P6 decision; the active queue is the only authorization.
- Keep third-party weights, benchmark data and private inventories out of the tree; respect each checkpoint's license.
- Keep hostnames, usernames, personal paths, serials and private IPs out of docs and evidence. Redact output before pasting it.
- Run the gate at the head you hand off; a green result at an earlier commit is stale.

## Adding a document

Put design notes under `docs/`, dated evidence under `docs/qa/YYYY-MM-DD-topic.md`, and proposed features under `openspec/changes/<change-id>/` using the CONTRIBUTING layout. Add entry points to this index.
