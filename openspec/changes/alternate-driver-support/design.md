## Decision

Add an observation-only kernel-driver probe and keep backend selection exactly
where it is: an explicit CUDA request either constructs the CUDA backend or
fails. The probe classifies `/proc/driver/nvidia/version` first, then falls back
to `/sys/module` presence, and enforces an operator assertion
(`RUSTILIO_CUDA_DRIVER=auto|proprietary|nvdriver`). `Auto` is informational;
`Require(k)` fails when the probe cannot confirm `k` or finds another known
kind. Unknown environment values and non-UTF-8 values fail closed.

## Why observation, not selection

nvdriver is a kernel-module drop-in that runs the unmodified NVIDIA userspace.
`cudarc` therefore loads the same `libcuda.so` on both drivers; there is no
separate userspace backend to select. A feature flag or runtime registry would
encode a distinction the userspace does not have and would invite exactly the
silent CPU substitution the backend contract forbids. The probe records identity
and refuses a false assertion; it does not invent a second execution path.

## Probe contract

- `classify` is pure and total. A readable banner wins; module presence is only
  a fallback. The nvdriver marker is checked before the shared `NVRM version:`
  prefix because an nvdriver banner satisfies both.
- `ProbeSources` has two methods (`read_first_line`, `exists`); `SystemSources`
  is the only OS-touching type. Tests inject a map-backed implementation, so no
  test mutates the environment or opens a device.
- `resolve_from` takes `Result<String, VarError>` rather than calling
  `std::env::var` internally, so a non-UTF-8 value cannot silently become
  `Auto` (edition 2024 also makes `set_var` unsafe, which keeps tests pure).
- Detail is single-line and capped before it reaches a log or CLI line.

## Placement

The probe runs after `is_culib_present()` and before `CudaContext::new`:
availability outranks identity, and a forced mismatch costs no device
initialization. `Cuda::description` gains `driver=<kind> (<source>)`; the frozen
`CUDA parity PASS` line is untouched.

## CI lane

The lane is advisory and pre-provisioned. It asserts a pinned driver version and
a visible device before any GPU work, never installs or loads a driver, records
host/driver/device/command/exit/execution, and reports hardware parity as
`NOT_RUN` when no device executed. Promotion to blocking is a separate recorded
owner decision after a green run on the pinned host.

## Execution

The work queue is `tasks.md`; the route is `sprint-plan.md`; the per-sprint
runbooks are under `sprints/`; the repository dispatch guide is
`openspec/SPRINTS.md`. Requirement IDs are adopted for this capability and
`openspec/gate-config.json` is advisory. Three lane requirements carry
owner-and-reason `NOT_RUN` dispositions; a marker on one of those rows is
rejected by the traceability gate until the behavior exists. Sprints 02–06 are
blocked on hardware, infrastructure, or a recorded owner decision, not on code.

## Non-claims and owners

No nvdriver + Pascal run exists. nvdriver's own matrix marks Pascal CUDA support
as branch-scoped (GP106 context creation fails with 999 on master `2294243b`),
and this engine has never executed its own Pascal path on any driver. Hardware
parity is therefore `BEHAVIOR-PENDING` with owner **TBD (D-4)**; the research
index records the falsifiable experiment. The OpenSpec change stays active until
a lane run exists; it is not archived here.
