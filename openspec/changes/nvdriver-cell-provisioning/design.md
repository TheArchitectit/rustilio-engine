# Design: nvdriver-cell-provisioning

## Identity without the ambiguous sysfs names

The research record is explicit that `/sys/module/nvidia/initstate` and
`/sys/module/nvidia_uvm/initstate` are shims under nvdriver — nvdriver creates
them pointing at `nvidia_rs` when it owns the stock device major
(`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:335`),
so `live` there is ambiguous by design and cannot distinguish lanes. The
template's current preflight both requires those names live and forbids the
loaded modules they name — unsatisfiable whenever the names are real
(proprietary) modules (driver audit item 1). The fix keys identity on what is
unambiguous: the `nvidia_rs` module present in `lsmod`, and the exact names
`nvidia`, `nvidia_uvm`, `nvidia_modeset`, `nvidia_drm` absent from `lsmod`
(exact-name matching so `nvidia_rs` is never caught by a prefix).

## NOT_RUN before any GPU step

`drv-lane-01`'s scenario requires a missing prerequisite to be recorded as a
blocked `NOT_RUN` with a named owner and to execute no GPU step; the template
currently hard-fails with `test -c` and writes no record (driver audit item 9).
The preflight therefore wraps each prerequisite in a check that writes the
record first (gate result `NOT_RUN`, owner `rustilio maintainers`, reason, UTC
date) to the job summary (`${GITHUB_STEP_SUMMARY}`, falling back to stdout)
and as a `::error::` annotation, then stops. Fail-closed is
unchanged: the lane never continues past a missing prerequisite.

## The readiness record

The window prerequisites already mandated by `docs/GPU-PLAN.md` — verified
watchdog, switched PDU, restart alerts, named owner with window and recovery
authority — become a `drv-lane-01` scenario so the lane spec and the plan agree
on what "pre-provisioned" means. The exact board identity stays in the
gitignored window record; tracked documents carry the cell label only.

## What this package does not do

No driver install, module load or device run is authorized here. The template
stays inert and undispatchable. The G3 nvdriver experiment remains gated on
the separate alternate-driver contract approval, which is absent. The BENCH.md
nvdriver rows carry the measured dev-cell bring-up-window results; they stay
`NOT_RUN` for anything the lane itself must produce (the pre-provisioned host's
runs, model parity, NVRTC) until that evidence exists.
