# Sprint plan — alternate-driver-support

**State:** active. Sprint 01 is done; 02–06 are blocked on hardware, infra, or
an owner decision.
**Work queue:** [`tasks.md`](tasks.md). A checked box there is the only
completion truth. This file is the route and the handoff map.
**Briefs:** [`sprints/`](sprints/). Each brief is a self-contained runbook.

## Route

| Sprint | Goal | Depends on | Owner role | Exit gate | Artifact |
| --- | --- | --- | --- | --- | --- |
| 01 Research and wiring | Make the track reviewable and fail-closed | — | engine writer + auditor | all local gates green; OpenSpec 40/40 | this branch |
| 02 Proprietary Pascal baseline | Prove the engine's own sm_61 path before any swap | approved hardware | hardware operator | `CUDA parity PASS`, exit 0 | `docs/qa/<date>-pascal-proprietary-baseline.md` |
| 03 VFIO nvdriver experiment | Test H1 on a disposable guest | 02 | hardware operator + reviewer | pass or documented boundary | `docs/qa/<date>-nvdriver-vfio-<gpu>.md` |
| 04 Lane provisioning | Stand up `gpu-nvdriver` on dedicated hardware | 03 + infra owner | infra operator | preflight passes; no install/load in CI | infra commit + image digest |
| 05 First green run and evidence | Produce acceptance evidence | 04 | CI operator + auditor | 3/3 green; bundle complete | evidence bundle + QA note |
| 06 Promotion and archive | Decide blocking; close the change | 05 + D-5 | lead + owners | recorded decision; archive ceremony | decision record + archive |

## Why this order

- **02 before 03.** The engine has never run its own Pascal path on any driver.
  A driver swap before a stock baseline confounds two unknowns. If 02 fails,
  the track stops: no later failure can be attributed.
- **03 before 04.** A lane built on an unproven configuration produces red
  runs that look like infrastructure faults. The experiment is manual and
  disposable; the lane repeats it unattended.
- **04 before 05.** The workflow cannot produce acceptance evidence until a
  runner with the right label exists.
- **06 last.** Promotion is a statement that the work is done; it is false
  until 05 has three green runs.

## Parallel work that is safe

- 04's *image build* and *patch review* can proceed while 02/03 run, provided an
  infra owner and a dedicated host exist. The first lane run still depends on
  03.
- Documentation updates for a sprint land with that sprint, not ahead of it.
- The read-only tree inventory and proposed ID map live in
  `openspec/proposals/tree-inventory/`; applying them is D-1. The dry-run
  harnesses for Sprints 02–03 live in `scripts/nvdriver/`. Neither changes this
  plan's blocked state.

## Branch and audit policy

- One branch per sprint: `work/nvdriver-sprint-<NN>` off the current
  `research/alternate-driver-support`, unless the lead says otherwise.
- This branch is main-based (off `origin/main` `244db17`) and carries no
  `.devgate/`; the DevGate-only gates in the sprint exit criteria (guardrails
  scan, regression, secret scan, `spec_traceability.py --require-dispositions`)
  run on the wiring branch `work/native-gates-and-bench`, and are otherwise
  `NOT_RUN` with a named blocker.
- The writer of a sprint is not its only validator. At sprint end, run the
  independent audit role (fresh session) against the produced artifacts and the
  gate commands. The audit reports `PASS`, `PASS WITH FINDINGS`, or `FAIL`.
- Only the lead commits and pushes. A red gate is a result; do not retry it
  into green.
- Every sprint updates `tasks.md` in the same diff as its evidence.

## Owner decisions this plan needs

| ID | Decision | Blocks |
| --- | --- | --- |
| D-4 | Owner and expiry of the hardware `NOT_RUN` row | 02, 03 |
| D-5 | Promote the lane to blocking, and on which green run | 06 |
| D-6 | Archive after research or keep active until a lane exists | 06 |
| D-7 | Whether to add a gap inventory so the advisory gap scan speaks | optional |

D-1 (requirement IDs) is now adopted for this capability. D-2 (gate-config
path) is now `openspec/gate-config.json` and stays advisory. D-3 (`.devgate`
submodule) is out of scope; do not touch `.gitmodules`.

## Definition of done for the change

The change is archivable only when every requirement in
`specs/cuda-driver-selection/spec.md` and `specs/nvdriver-ci-lane/spec.md` is
either marker-covered by a named test or backed by a recorded green run, and
`spec_traceability.py --require-dispositions` reports 0 pending `drv-lane-*`
rows. The three current `NOT_RUN` dispositions (drv-lane-01, -03, -05) are the
remaining gap.
