# Sprint plan — alternate-driver-support

**State:** active. Sprint 00 is wired (no live PASS recorded in this change's
committed evidence); 01 is DONE on historical green evidence (`828b9cd`) and the
current-head Rust gates are measured green on Rust 1.101.0 (2026-12-26, `docs/qa/2026-12-26-stable-1101-matrix.md`), closing the previously unmeasured 1.101.0 engine matrix (the recorded 1.100.1 matrix is also green); 02–06 are blocked on
hardware, infra, or an owner decision.
**Work queue:** [`tasks.md`](tasks.md). A checked box there is the only
completion truth. This file is the route and the handoff map.
**Briefs:** [`sprints/`](sprints/). Each brief is a self-contained runbook.

## Route

| Sprint | Goal | Depends on | Owner role | Exit gate | Artifact |
| --- | --- | --- | --- | --- | --- |
| 00 Provenance gate | Keep every claim on the live upstream tip | — | software provenance maintainer | live `PASS` refresh and an `--expect` handoff | nvdriver run-start SHA in evidence, separate from the static engine base |
| 01 Research and wiring | Make the track reviewable and fail-closed | — | engine writer + auditor | historical Sprint 01 gates green at their recorded head (OpenSpec 52/52 there; 63/63 at the current head — 53/53 when recorded, corrected 2026-12-26, see tasks.md's dated corrections) | this change |
| 02 Proprietary Pascal baseline | Prove the engine's own sm_61 path before any swap | approved single-GPU VFIO cell | hardware operator | `CUDA parity PASS`, exit 0 | `docs/qa/<date>-pascal-proprietary-baseline.md` |
| 03 VFIO nvdriver experiment | Test H1 on the same disposable guest | G1 PASS + 02 PASS + alternate contract approval (currently absent) | hardware operator + reviewer | PASS, or FAIL at a documented boundary; never boundary-green | `docs/qa/<date>-nvdriver-vfio-<gpu>.md` |
| 04 Lane provisioning | Stand up `gpu-nvdriver` in the approved VFIO guest | 03 PASS + infra owner | infra operator | preflight passes; no install/load outside guest | infra commit + image digest |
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
  infra owner and approved dedicated virtualization host exist. No device work
  occurs on that host: the lane runs only in a disposable VFIO guest with exactly
  one assigned GPU, under the GPU plan's watchdog, PDU, alert, owner and recovery
  authority requirements. The first lane run still depends on 03 PASS.
- Documentation updates for a sprint land with that sprint, not ahead of it.

## Branch and audit policy

- Every nvdriver task, including review or audit, refreshes the dedicated clone
  at start and records its SHA. Before relying on a prior claim, run
  `python3 -B scripts/check-nvdriver.py --expect <prior-claim-sha>`. Before every
  qualification, evidence write or handoff, run
  `python3 -B scripts/check-nvdriver.py --verify-only --expect <run-start-sha>`.
  There is no once-only review exception. Drift invalidates the current claim:
  refresh, record a new run-start identity, and repeat the affected review or
  qualification. Exact-SHA historical citations remain valid only as history.
  Fixed SHAs quoted in this package are records, not pins.
- One branch per sprint off the lead-verified integrated engine revision
  `6c90caa1d2140725a9cfecef1ae25d03c288249f`, labeled at the lead's choice; the
  lead may say otherwise. That is the static engine base (diff base
  `6c90caa`). It is not the nvdriver identity: the nvdriver run-start SHA is
  refreshed per task and recorded separately in evidence. Do not assume a
  separate CI-wiring branch.
- The integrated gate overlay at that revision tracks the gate inputs
  (`.guardrails/scope.json`, `openspec/gate-config.json`,
  `.guardrails/spec-dispositions.json`); a physical `.devgate/` at the
  repository root is the optional untracked tool that runs the DevGate exit
  gates (guardrails scan, regression, secret scan,
  `spec_traceability.py --require-dispositions`). The diff base is `6c90caa`;
  `--all` differs in semantics from the diff gate (old `915/900` pre-existing),
  and this head has 8 unresolved scanner findings, so those gates are not
  green. Rust gates are measured green on the 1.101.0 toolchain this host
  carries (2026-12-26, `docs/qa/2026-12-26-stable-1101-matrix.md`;
  `docs/qa/2026-12-26-g0-cargo-cell.md` remains green on the recorded 1.100.1),
  so the 1.101.0 engine matrix is no longer an unmeasured item.
- The writer of a sprint is not its only validator. At sprint end, run the
  independent audit role (fresh session) against the produced artifacts and the
  gate commands. The audit reports `PASS`, `PASS WITH FINDINGS`, or `FAIL`.
- Only the lead commits and pushes. A red gate is a result; do not retry it
  into green.
- Every sprint updates `tasks.md` in the same diff as its evidence.

## Owner decisions this plan needs

D-4..D-8 are settled by the owner (the `rustilio maintainers` role) on
2026-12-26. The `BLOCKED: architect input` marker this project once recorded on
these rows is void as a decision gate: this is an AI-driven project and the
owner settles owner decisions; a marker never substitutes for one.

| ID | Decision | Settled |
| --- | --- | --- |
| D-4 | Owner and expiry of the hardware `NOT_RUN` row | owner `rustilio maintainers`, expiry `2027-01-25` (re-review or the first nvdriver cell window, whichever comes first); applied to the hardware `NOT_RUN` dispositions (`drv-lane-01`, `drv-lane-03`, `p5-nv-01`, `p5-nv-04`) and the `docs/BENCH.md` nvdriver rows |
| D-5 | Promote the lane to blocking, and on which green run | promote to blocking only on a recorded first green run on the provisioned host, decided and recorded by `rustilio maintainers`; until then the lane stays advisory |
| D-6 | Archive after research or keep active until a lane exists | keep active until a lane exists — nvdriver is the primary GPU path for this project and the named resume goal is a working GPU on it |
| D-7 | Whether to add a gap inventory so the advisory gap scan speaks | no inventory now; the advisory gap scan stays silent-until-inventoried, revisit only if the scan is promoted to blocking |
| D-8 | Owner and expiry of the non-hardware gate-debt dispositions | owner `rustilio maintainers`, expiry `2027-01-25` on the same re-review basis; applied to every `.guardrails/spec-dispositions.json` row outside D-4's hardware scope (`docs-only-deliverable`, `record-deliverable`, `tooling-hold`, `build-hold`, `open-gate-debt`), settled by the maintainer 2026-12-26 |

D-1 (requirement IDs) is now adopted for this capability. D-2 (gate-config
path) is now `openspec/gate-config.json` and stays advisory. D-3 (`.devgate`
submodule) is out of scope; do not touch `.gitmodules`. D-4 covers hardware
only; the software provenance gate (Sprint 00 / `drv-lane-07`) is owned by that
sprint's software provenance maintainer role, not D-4. D-8 covers exactly the
rows D-4 does not — each disposition row names its decision in its `decision`
field.

## Definition of done for the change

The change is archivable only when every requirement in
`specs/cuda-driver-selection/spec.md` and `specs/nvdriver-ci-lane/spec.md` is
either marker-covered by a named test or backed by a recorded green run, and
`spec_traceability.py --require-dispositions` reports 0 pending `drv-lane-*`
rows. The three current `NOT_RUN` dispositions (drv-lane-01, -03, -05) are the
remaining gap.
