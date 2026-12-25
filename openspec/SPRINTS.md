# Sprint dispatch guide

This is the agent-facing guide for active OpenSpec changes in this repository.
It says how a sprint is claimed, executed, audited and handed off. The work
queue and the truth live in each change's `tasks.md`; the route lives in its
`sprint-plan.md`.

## Active changes

| Change | Plan | State |
| --- | --- | --- |
| `alternate-driver-support` | [`changes/alternate-driver-support/sprint-plan.md`](changes/alternate-driver-support/sprint-plan.md) | active; Sprint 01 done, 02–06 blocked |

## Proposed planning-only changes

The entry below is a proposal. It is not in the active queue, authorizes no
implementation, hardware, model run, download, CI dispatch or commit, and must
not be claimed or executed.

| Change | Plan | State |
| --- | --- | --- |
| `local-inference-2026` | [`changes/local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) | proposed; planning only; not started |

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
2. **No driver install, module load, service restart or device reset** outside a
   disposable VFIO guest explicitly authorized for Sprint 03. Never on build-host,
   build-host, or the development workstation.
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
8. **Main-based branches have no `.devgate/`.** DevGate-only gates (guardrails
   scan, regression, secret scan, `spec_traceability.py --require-dispositions`)
   are `NOT_RUN` with a named blocker unless the wiring branch's `.devgate/` and
   `.guardrails/` overlay (`scope.json`, `secret-allowlist.json`) are both
   available; a bare `.devgate/` scans a different tree. The OpenSpec CLI and the
   Rust gates still apply and must run.

## How to claim a sprint

1. Read, in order: the change's `tasks.md`, the sprint brief under `sprints/`,
   the research index (`docs/research/alternate-driver-support/README.md`), and
   the capability specs.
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
