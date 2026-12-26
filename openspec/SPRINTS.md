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

The existing GPU workflow was relocated to
`ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`. It is inert, not safe to
dispatch, and not a product dependency. Sprint 04 and 05 describe a historical
provisioning outline; treat it as blocked work, not an active dispatch
instruction. Enabling or scheduling the workflow is a separate reviewed step.

Decided GPU priority, not execution approval: the [GPU plan](../docs/GPU-PLAN.md)
makes Rust `nvdriver` the lead engineering target under the unchanged userspace,
with the stock driver kept as the control. Owner decisions D-4..D-8 settled
2026-12-26 (see the Owner decisions table below and the lane sprint-plan); no
D-LI-05/07 decision changes and no hardware step is approved. The alternate driver requires a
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
| `alternate-driver-support` | [`changes/alternate-driver-support/sprint-plan.md`](changes/alternate-driver-support/sprint-plan.md) | active; Sprint 01 DONE on historical green evidence (`828b9cd`), the recorded 1.100.1 matrix green and the current-head 1.101.0 engine matrix measured green (`docs/qa/2026-12-26-stable-1101-matrix.md`); owner decisions D-4..D-8 settled 2026-12-26 (see the plan's table); 02–06 proceed on their recorded gates |
| `nvdriver-cell-provisioning` | [`changes/nvdriver-cell-provisioning/tasks.md`](changes/nvdriver-cell-provisioning/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the named resume goal — a pre-provisioned nvdriver cell. Records the owner decisions D-4..D-8 settled 2026-12-26 (hardware `NOT_RUN` rows: owner `rustilio maintainers`, expiry `2027-01-25`; lane promotion only on a recorded first green run; keep active until a lane exists; no gap inventory; non-hardware gate debt under the named classes, owner/expiry as D-8), rules the `BLOCKED: architect input` marker void and sweeps it from every disposition row, fixes the unsatisfiable template host preflight and the missing `NOT_RUN` record step (driver audit items 1 and 9), and adds the readiness-record scenario to `drv-lane-01`; window rows open, the rows the lane itself must produce in `docs/BENCH.md` stay `NOT_RUN`, and the dev-cell fixture rows measured in the supervised bring-up window do not substitute for them; every task ticked only by the post-commit audit |
| `alpha-release-discipline` | [`changes/alpha-release-discipline/sprint-plan.md`](changes/alpha-release-discipline/sprint-plan.md) | active; offline release tooling only, not an authorized release |
| `evidence-governance-addenda` | [`changes/evidence-governance-addenda/tasks.md`](changes/evidence-governance-addenda/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active documentation; change #5 of release window #1, closed 2026-12-25. The release cut is DONE: tags `v0.1.0-alpha.1` (cadence) and `v0.1.0` (doc-version-01) are cut and pushed at the release commit `0feaba0753ccb52d0b001f899c73848c39e49f7a`. A release is REQUIRED before any further change package; release windows #2 and #3 are closed by `v0.1.0-alpha.2` and `v0.1.0-alpha.3`, and window #4 was closed by `v0.1.0-alpha.4` (postcheck at HEAD: `count=1 latest=v0.1.0-alpha.4 next=v0.1.0-alpha.5`), so window #5 is open under the standing cadence rule. Task 2.4 (this SPRINTS registration) is satisfied by this row, pending the post-commit audit tick; task 1.8 stays open pending the audit re-run (O-REV-2/5/6 are no longer named gaps: their ids and proof bindings land in `orev-ruling-bindings`) |
| `driver-offline-preflight` | [`changes/driver-offline-preflight/tasks.md`](changes/driver-offline-preflight/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; addendum implemented -- `src/driver/preflight.rs` (the `NvrtcSources` seam and `SystemNvrtcSources`), its call site in `src/cuda.rs`, and `tests/preflight.rs` (fail-closed doubles) and `tests/preflight_bin_test.rs` (process-boundary parity observation plus the two `#[ignore]`d real-toolkit positive tests); every cargo-driven task still open and cargo validation `NOT_RUN` (builds paused: page-cache investigation) |
| `nvrtc-pin-first-only` | [`changes/nvrtc-pin-first-only/tasks.md`](changes/nvrtc-pin-first-only/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the GAP-DRV-07 exit implemented on code -- first-only `RUSTILIO_NVRTC` pin in runtime `select` (`src/nvrtc_compat/mod.rs`), always-run seam tests in `src/nvrtc_compat/pin_policy_tests.rs`; every task open and cargo validation `NOT_RUN` (builds paused: page-cache investigation) |
| `cuda-loader-interposer-bound` | [`changes/cuda-loader-interposer-bound/tasks.md`](changes/cuda-loader-interposer-bound/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the GAP-DRV-09 exit implemented on code -- `# Bound` module docs and an always-run decision-table test in `src/cuda_soname.rs` bounding the global `dlopen` interposition to the exact unversioned `libcuda.so`; every task open and cargo validation `NOT_RUN` (builds paused: page-cache investigation) |
| `orev-ruling-bindings` | [`changes/orev-ruling-bindings/tasks.md`](changes/orev-ruling-bindings/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the three remaining O-REV ruling gaps closed as id assignments -- `gate-int-05`, `alpha-rel-03` and `chat-api-02` restate existing requirements verbatim with source markers on `tests/test_release.py` and `tests/local_chat_api.rs`; every task open, `gate-int-05` unproven (no executable surface) and cargo validation `NOT_RUN` (builds paused: page-cache investigation) |
| `review-wave2-corrections` | [`changes/review-wave2-corrections/tasks.md`](changes/review-wave2-corrections/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; applies the six findings of the post-`d76f2f7` review with no requirement delta -- two driver-doc corrections and one citation fix, a dated correction record, the `recovered()` strict boundary (`count > limit`) with a measured boundary test, and the `chat-api-02` acceptance-scenario asserts (`NOT_RUN` until compiled); every task open |
| `external-audit-wave4-remediation` | [`changes/external-audit-wave4-remediation/tasks.md`](changes/external-audit-wave4-remediation/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; implements the external audit's safety and supply-chain findings with no requirement delta -- verified-handle artifact continuity plus a replacement-inode test (AUD-03), Linux-only compilation with a named `compile_error!` and an allocation-free `interposed_open` (AUD-07/AUD-12), and the `libloading` pin (AUD-10); Containerfile hash pinning `NOT_RUN` (needs the real artifacts) and MSRV stays GAP-DRV-06's question; every Rust row `NOT_RUN` while builds are paused; every task open |
| `external-audit-wave3-corrections` | [`changes/external-audit-wave3-corrections/tasks.md`](changes/external-audit-wave3-corrections/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; applies the three gate/config defects of the external audit at `4a0b1b5` with no requirement delta -- the overlay-present scenario for the product-plan validator (AUD-04), the flagless portable `PREVENT-DRV-004` pattern with a compile-every-enabled-rule prevention test (AUD-05), and a path-scoped `.gitleaks.toml` allowlist (AUD-06, tool run `NOT_RUN`: not installed); PR #4 untouched; every task open |
| `device-parity-window-2026-12-26` | [`changes/device-parity-window-2026-12-26/tasks.md`](changes/device-parity-window-2026-12-26/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the first supervised fixture-parity window recorded in `docs/BENCH.md` (A16 stock lane fixture gate PASS, 14 deltas at 0.0e0, the prepared-logit fixtures and the NVRTC compile-success paths; the lane's own CI rows stay NOT_RUN, while the nvdriver fixture rows are measured on this dev cell in the later supervised bring-up window; the tracked 2026-12-24 out-of-envelope history record is not displaced), the owner ruling of 2026-12-26 amending the `device-qualification` envelope into the three run classes (qualification, supervised fixture parity, supervised driver bring-up), and `docs/BENCH.md` as the growing per-cell/per-lane bench surface; every task ticked only by the post-commit audit |
| `external-pr4-integration` | [`changes/external-pr4-integration/tasks.md`](changes/external-pr4-integration/tasks.md) (no `sprint-plan.md`; the queue is `tasks.md`) | active; the credit-preserving landing of PR #4 (`ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f`, merged at `19e8f13` with a re-lay restoring the verified-read chain over the superseded hunks and a claims-fix adjudicating the issue #3 design internals), plus the fmt-debt addendum for the over-width multi-arg asserts; the Q5_0 fixture hardening is a named follow-up (size cap + builds paused); every task ticked only by the post-commit audit |

## Proposed planning-only changes

The entries below are proposals. They are not in the active queue, authorize no
implementation, hardware, model run, download, CI dispatch or commit, and must
not be claimed or executed.

| Change | Plan | State |
| --- | --- | --- |
| `local-inference-2026` | [`changes/local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) | proposed; planning only; not started |
| `recover-cpu-verification` | [`changes/recover-cpu-verification/sprint-plan.md`](changes/recover-cpu-verification/sprint-plan.md) | proposed; planning only; not started |
| `recover-packed-dense` | [`changes/recover-packed-dense/sprint-plan.md`](changes/recover-packed-dense/sprint-plan.md) | proposed; planning only; not started |

## Registered packages outside the active queue

The packages below are registered so the guide names them; they are not in the
active queue. Listing a package here authorizes no implementation, hardware,
model run, download, CI dispatch or commit; each row states only the disposition
that exists today. The 2026-12-25 re-documentation wave that names these
packages is owned by the active change `evidence-governance-addenda`, registered
in the Active changes table above.

| Package | Plan | Disposition |
| --- | --- | --- |
| `nvrtc-generation-selection` | [`changes/nvrtc-generation-selection/sprint-plan.md`](changes/nvrtc-generation-selection/sprint-plan.md) | implemented; offline code and unit tests committed at HEAD and pending independent audit. Its committed QA record documents a device cell, but that cell is out-of-envelope bare-metal history, so the device result is proven only as labelled history and supports no envelope-gated claim. Its task boxes stay OPEN because the device-exercise tasks need an in-envelope run and a docs wave never ticks them — the post-commit audit owns every tick |
| `strata-parity-baseline` | [`changes/strata-parity-baseline/tasks.md`](changes/strata-parity-baseline/tasks.md) (no `sprint-plan.md`; only an ordering note under `sprints/`) | documentation programme, not dispatched; two boxes are checked as committed history (release pin, product inventory) and four remain open; status unresolved `NOT_RUN` (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) on whether it is superseded by the `local-inference-2026` parity ledger |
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
  hand off, writes the evidence note, and marks only tasks a command produced.
- **Auditor** — a different session. It re-runs the gates, reads the artifacts
  (not the writer's reasoning), and returns `PASS`, `PASS WITH FINDINGS`, or
  `FAIL` with file:line findings.
- **Lead** — reconciles findings, decides, and is the only role that commits and
  pushes.

The writer is never the only validator. A sprint with no independent audit is
not done.

## Rules

1. **One branch per sprint**, `work/<change>-sprint-<NN>`, off the change
   branch unless the lead says otherwise.
2. **All device work is VFIO-only.** Stock baselines, experiments and lane runs
   require an isolated disposable guest on approved dedicated hardware with
   exactly one assigned GPU; bare-metal device work is forbidden. Before a
   window, require a verified watchdog, switched PDU, restart alerts, and a named
   owner with window and recovery authority. **No driver install, module load,
   service restart or device reset** occurs outside that guest — never on a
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
   disposition ledger in the same diff.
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

D-4..D-8 are settled by the owner role (`rustilio maintainers`) on 2026-12-26;
the `BLOCKED: architect input` marker once recorded on these rows is void as a
decision gate (this is an AI-driven project and the owner settles owner
decisions). The authoritative table is in
`openspec/changes/alternate-driver-support/sprint-plan.md`.

| ID | Decision | Settled 2026-12-26 | Blocks |
| --- | --- | --- | --- |
| D-4 | Owner and expiry of the hardware `NOT_RUN` row | owner `rustilio maintainers`, expiry `2027-01-25` | Sprint 02/03 |
| D-5 | Promote the nvdriver lane to blocking, and on which green run | promote only on the recorded first green run | Sprint 06 |
| D-6 | Archive the change after research, or keep active until a lane exists | keep active until a lane exists | Sprint 06 |
| D-7 | Add a gap inventory so the advisory gap scan speaks | no inventory now | optional |
| D-8 | Owner and expiry of the non-hardware gate-debt dispositions | owner `rustilio maintainers`, expiry `2027-01-25` | none (gate debt) |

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
  qualification; P6.2a owns release-envelope second-graph qualification (the
  CPU/runtime contract). Each records its own evidence and neither cross-credits
  the other. With no device claim, the P5.2 row stays `NOT_RUN`.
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

## Starting a new active change

Create `openspec/changes/<change>/` with proposal, design, tasks, traceability,
spec deltas and a sprint plan; add it to the table above; keep the work queue in
`tasks.md`. Do not add requirement IDs without a marker or a disposition — the
traceability gate will report it as unhandled.
