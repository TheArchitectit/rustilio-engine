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
with the stock driver kept as the control. No D-4/D-5 or D-LI-05/07 decision
changes and no hardware step is approved. The alternate driver requires a
separate contract approval it does not have and stays an independent HOLD for
official qualification gates.

Driver source tracks the live upstream tip, not a frozen commit. The only pinned
value is the canonical URL `https://github.com/nvdriver/nvdriver.git`; upstream
HEAD is discovered symbolically on every run and there is no pin JSON.

## Active changes

| Change | Plan | State |
| --- | --- | --- |
| `alternate-driver-support` | [`changes/alternate-driver-support/sprint-plan.md`](changes/alternate-driver-support/sprint-plan.md) | active; Sprint 01 done, 02–06 blocked |
| `alpha-release-discipline` | [`changes/alpha-release-discipline/sprint-plan.md`](changes/alpha-release-discipline/sprint-plan.md) | active; offline release tooling only, not an authorized release |

## Proposed planning-only changes

The entries below are proposals. They are not in the active queue, authorize no
implementation, hardware, model run, download, CI dispatch or commit, and must
not be claimed or executed.

| Change | Plan | State |
| --- | --- | --- |
| `local-inference-2026` | [`changes/local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) | proposed; planning only; not started |
| `recover-cpu-verification` | [`changes/recover-cpu-verification/sprint-plan.md`](changes/recover-cpu-verification/sprint-plan.md) | proposed; planning only; not started |
| `recover-packed-dense` | [`changes/recover-packed-dense/sprint-plan.md`](changes/recover-packed-dense/sprint-plan.md) | proposed; planning only; not started |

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
   optional local tools, never a required gate input. A missing
   `secret-allowlist.json` is not a prerequisite. When a required tool is
   absent, its gate is `NOT_RUN` with a named blocker, never PASS and never a
   waiver. The OpenSpec CLI and the Rust gates still apply and must run.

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
- The local gate is green at the handed-off head, or a pre-existing failure is
  identified as such with evidence.
- `spec_traceability.py --require-dispositions` reports 0 unhandled IDs.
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

## Starting a new active change

Create `openspec/changes/<change>/` with proposal, design, tasks, traceability,
spec deltas and a sprint plan; add it to the table above; keep the work queue in
`tasks.md`. Do not add requirement IDs without a marker or a disposition — the
traceability gate will report it as unhandled.
