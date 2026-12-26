# Proposal: nvdriver-cell-provisioning

## Why

The named resume goal for this project is a working GPU on the nvdriver lane
before any public opening, and the rows only that lane can produce are blocked
on the same absence: no pre-provisioned nvdriver cell exists (`docs/BENCH.md`,
the blocker on every `A16 | nvdriver` row the lane itself must supply —
pre-provisioned-host CI runs, NVRTC on the lane, model parity). The dev-cell
fixture rows measured in the supervised bring-up window
(`device-parity-window-2026-12-26`) do not close any of them. The setup kit
(`ops/ci/nvdriver-lane/README.md`)
deliberately carries no provisioning procedure and states that lane work needs
"a new reviewed change with its own entry criteria, host authorization and
rollback plan" — this is that change.

Two tracked defects also keep any future lane run from being honest: the
template's host preflight is unsatisfiable as written (driver audit item 1 — it
requires the `nvidia`/`nvidia_uvm` initstate names live while forbidding the
loaded modules those names imply, whereas the research record shows those sysfs
names are ambiguous shims under nvdriver
(`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:335`)),
and a missing device exits 1 without the `NOT_RUN` record `drv-lane-01`
requires (driver audit item 9).

Owner decision D-4 was open ("name the owner and expiry for the hardware
`NOT_RUN` row", `docs/GPU-PLAN.md`, section "Plan amendments and ratified
requirements", item 2): the hardware `NOT_RUN` dispositions
had carried the `BLOCKED: architect input (see evidence-governance-addenda)`
marker with no owner or expiry. The owner settles it in this package (2026-12-26):
owner `rustilio maintainers`, expiry `2027-01-25` (re-review or the first
nvdriver cell window, whichever comes first). The owner also settles D-5, D-6,
D-7 and D-8 the same day (`alternate-driver-support/sprint-plan.md`), and rules the
`BLOCKED: architect input` marker void as a decision gate across the project:
this is an AI-driven project and the owner settles owner decisions; a marker
written into a tracked file by an agent never substitutes for one. The marker
is swept from all 32 `.guardrails/spec-dispositions.json` rows that carried it
(owner `rustilio maintainers`, expiry `2027-01-25`); each row keeps its real
blocker (missing measurement, unprovisioned cell, or undelivered implementation).

## What Changes

- **Owner decisions recorded and applied**: D-4 (hardware `NOT_RUN` rows:
  owner `rustilio maintainers`, expiry `2027-01-25`), D-5 (promote the lane to
  blocking only on a recorded first green run on the provisioned host), D-6
  (keep the change active until a lane exists — nvdriver is the primary GPU
  path), D-7 (no gap inventory now), D-8 (non-hardware gate debt carried under
  the named classes, owner/expiry as D-8). The `BLOCKED: architect input` marker is
  void as a decision gate and is swept from every disposition row that carried
  it. The `docs/BENCH.md` rows the lane itself must produce carry owner/expiry
  and stay `NOT_RUN`; the dev-cell fixture rows are measured and never
  substituted for them.
- **Provisioning contract** (`specs/nvdriver-ci-lane/spec.md`, MODIFIED
  `drv-lane-01`): a readiness record naming the watchdog, switched PDU, restart
  alerts, owner, window and recovery authority becomes part of the
  pre-provisioned-host assertion — the `docs/GPU-PLAN.md` window prerequisites
  land as a lane scenario. No new requirement ids.
- **Template preflight fix** (`ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`):
  nvdriver identity comes from the loaded `nvidia_rs` module and the exact-name
  absence of the proprietary `nvidia` family in `lsmod`, never from the
  ambiguous `nvidia`/`nvidia_uvm` sysfs names; every missing prerequisite emits
  a `NOT_RUN` record with a named owner and executes no GPU step
  (`drv-lane-01`'s scenario; driver audit items 1 and 9). The template stays
  inert and undispatchable; this package authorizes no driver work.
- **Runbook as open rows** (tasks): entry-criteria verification, readiness
  record, disposable single-GPU VFIO guest shape, rollback and power-cycle
  authority — the reviewed procedure the kit README demands, each row open
  until an executed window produces its evidence.
- **`docs/BENCH.md`**: the dev-cell bring-up-window rows are measured; rows the
  lane itself must produce stay `NOT_RUN`, and their blocker text names this
  package and the D-4 owner/expiry.

## Impact

- Affected specs: `nvdriver-ci-lane` (one MODIFIED requirement; no new ids).
- No device run, driver install or module load is authorized or performed by
  this package; the lane's own rows stay `NOT_RUN` until its measured cell exists.
- The separate alternate-driver contract approval required for the G3
  nvdriver experiment remains absent and unmodified.
