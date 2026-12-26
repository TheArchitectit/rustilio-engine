# Tasks

The post-commit independent audit owns every tick; the author checks nothing.
No box in this file is ticked by a change commit. No device run, driver install
or module load is authorized by this package — the window rows stay open until
an executed window produces measured evidence.

## Owner decisions (settled 2026-12-26)

- [ ] Record D-4..D-8 in the owner-decision table
  (`openspec/changes/alternate-driver-support/sprint-plan.md`): hardware
  `NOT_RUN` rows are owned by `rustilio maintainers` with expiry `2027-01-25`
  (re-review or the first nvdriver cell window, whichever comes first); D-5
  promotes the lane to blocking only on a recorded first green run; D-6 keeps
  the change active until a lane exists (nvdriver is the primary GPU path);
  D-7 adds no gap inventory now; D-8 settles the non-hardware gate-debt rows
  under the named classes with the same owner/expiry. Implemented on this pass. Evidence needed:
  inspected.
- [ ] Apply the settled owner/expiry to the hardware `NOT_RUN` dispositions in
  `.guardrails/spec-dispositions.json` (all four D-4 rows: `drv-lane-01`,
  `drv-lane-03`, `p5-nv-01`, `p5-nv-04`) and in the
  `alternate-driver-support` traceability and closure rows, replacing the
  `BLOCKED: architect input (see evidence-governance-addenda)` owner/expiry
  literals with `rustilio maintainers` / `2027-01-25` and rewriting the reason
  text to name the settled D-4. The same marker is swept from all 32
  disposition rows that carried it — the marker is void as a decision gate in
  this AI-driven project — each row keeping its real blocker. The same pass
  dispositions the marker-free `gate-int-05`, which
  `spec_traceability.py --require-dispositions` reported unhandled. Implemented
  on this pass. Evidence needed: inspected;
  `spec_traceability.py --require-dispositions` clean.

## Fail-closed template preflight (driver audit items 1 and 9)

- [ ] Fix the unsatisfiable host preflight in
  `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`: nvdriver identity is the
  loaded `nvidia_rs` module plus the exact-name absence of `nvidia`,
  `nvidia_uvm`, `nvidia_modeset`, `nvidia_drm` in `lsmod`; the ambiguous
  `nvidia`/`nvidia_uvm` initstate shims
  (`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:335`)
  are not identity evidence and the contradictory `initstate == live` checks
  are removed. Implemented on this pass. Evidence needed: inspected (the
  template is inert; no run).
- [ ] Add the `NOT_RUN` record step the `drv-lane-01` scenario requires: every
  missing prerequisite (module absent, proprietary module loaded, missing
  device node, dmesg stop condition) writes a `NOT_RUN` record naming the
  owner `rustilio maintainers` and the reason before any GPU step, then stops
  the lane. Implemented on this pass. Evidence needed: inspected (the template
  is inert; no run).

## Provisioning contract

- [ ] MODIFIED `drv-lane-01` in `specs/nvdriver-ci-lane/spec.md`: the
  pre-provisioned-host assertion includes a readiness record naming the
  watchdog, switched PDU, restart alerts, owner, window and recovery authority
  (the `docs/GPU-PLAN.md` window prerequisites as a lane scenario). Implemented
  on this pass. Evidence needed: inspected; `openspec validate --strict`.
- [ ] Register this package in `openspec/SPRINTS.md`, add its
  `openspec/SHA-PROVENANCE.md` row (`new-this-wave` with the base it was cut
  from), regenerate `openspec/INDEX.md`, rebuild the proof ledger. Implemented
  on this pass. Evidence needed: measured gate run.

## Window rows (open until executed; nothing here runs them)

- [ ] Entry-criteria verification on the candidate host: watchdog loaded and
  its device present, switched PDU reachable, restart-counter alerts armed, a
  named owner with window and recovery authority — recorded as a run-start
  readiness record (exact board identity only in the gitignored window
  record). Evidence needed: measured readiness record in a dated `docs/qa/`
  note. Blocker: switched-PDU reachability and restart-counter alerts are
  still unverified (carried).
- [ ] Provision the disposable single-GPU VFIO guest on the dedicated
  single-tenant headless host: entry criteria are the readiness record above
  plus the envelope in `docs/GPU-PLAN.md` (single-GPU VFIO-only disposable
  guest, stock pre-provisioned userspace, no driver install/load outside the
  guest). The historical steps in
  `docs/research/alternate-driver-support/04-ci-runner-infra.md` are background
  only, not instructions. Rollback and power-cycle authority are named in the
  readiness record; a failed bring-up discards the guest and power-cycles under
  that authority. Evidence needed: measured inventory record.
- [ ] First window: the stock baseline (`check-cuda 0`, exit 0 plus the parity
  line) on the same cell before any nvdriver step. Evidence needed: measured
  cell record.
- [ ] The nvdriver experiment itself stays behind the separate alternate-driver
  contract approval, which is absent: no `nvidia_rs` load happens without it.
  Evidence needed: a recorded contract approval, then a measured run.
- [ ] Flip the `docs/BENCH.md` nvdriver rows from `NOT_RUN` only on measured
  evidence from the rows above; until then their blocker text names this
  package and the D-4 owner/expiry (applied on this pass). Evidence needed:
  measured rows.

## Notes

Cut from `9b3367cf03e8d9568f65b9f7b8795dea8050c319` (the 2026-12-26 label and
closure corrections commit); registered `new-this-wave` in
`openspec/SHA-PROVENANCE.md` against that base.

The three device classes (a qualification run, a supervised fixture-parity
device-lane check and a supervised driver bring-up window) are defined in
`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`
and carried in `openspec/changes/alternate-driver-support/tasks.md`. Every row
noted as a qualification-class run above is one: full envelope, stock
pre-provisioned driver, no driver install/load/reset, and a recorded safety
approval first. The lane's own window must obey the qualification class; the
measured dev-cell nvdriver rows come from the supervised driver bring-up
window and deliver no lane row.
