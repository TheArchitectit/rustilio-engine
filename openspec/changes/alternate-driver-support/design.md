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
- The forced-mismatch/negative path is proven offline with injected
  `ProbeSources` in `tests/driver.rs`; a dispatch-free G0 preflight over fakes is
  planned (`docs/GPU-PLAN.md` G0) but not yet passing. No negative case runs on a
  device or the lane host.

## Placement

The probe runs after `is_culib_present()` and before `CudaContext::new`:
availability outranks identity, and a forced mismatch costs no device
initialization. `Cuda::description` gains `driver=<kind> (<source>)`; the frozen
`CUDA parity PASS` line is untouched.

## CI lane

The lane is advisory and pre-provisioned. It asserts the expected driver
version and a visible device before any GPU work, never installs or loads a
driver, records host/driver/device/command/exit/execution, and reports hardware
parity as `NOT_RUN` when no device executed. Promotion to blocking is a separate
recorded owner decision after a green run on the provisioned host.

## Source provenance

There is no pinned nvdriver commit. The canonical URL is the only fixed
identifier, and every task discovers the default branch and tip symbolically,
fast-forwards a dedicated clean clone, and records the run-start SHA. Review and
handoff re-run the check with `--expect` in verify-only mode, so an advance
during the run invalidates the claim instead of passing it. Historical SHAs in
the research and sprint notes (`1980a84`, `2294243b`) record what was read then;
they are not requirements. The gate reads source identity only: no install,
build, load or device step.

`scripts/rebuild.py` (`drv-lane-08`) makes that identity a property of every
run, not of the tasks that remember it. It refreshes the explicit per-session
`NVDRIVER_SOURCE` clone at run start, resolves the official live
`channel-rust-stable.toml` (checksum verified) against the actual `rustc -Vv`,
`cargo -Vv`, `rustfmt` and Clippy identities, exports `RUST_VERSION`, full
rustc `RUST_COMMIT`, Cargo's distinct full `CARGO_COMMIT`, the exact
`RUSTUP_TOOLCHAIN` and a unique `CARGO_TARGET_DIR` to the wrapped command, and
re-verifies both live identities and the clean attached engine HEAD after it
exits. Cargo is matched to the parenthesized commit in `pkg.cargo.version`,
never `pkg.cargo.git_commit_hash` or rustc's commit. Compiler substitutions are
refused. Local hosts update stable; CI installs nothing and must match the
preinstalled toolchain exactly. There is no stale or offline fallback, and the image build itself stays `NOT_RUN` here.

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

## Addendum 2026-12-25 (GAP-DOC-01): the PASS gate names what the engine prints

The acceptance gate in these sprints matched `CUDA parity PASS (atol=1e-5, rtol=1e-5)`, but the engine prints its `f32` constants through `Display`, which renders `1e-5` positionally: the emitted line is `CUDA parity PASS (atol=0.00001, rtol=0.00001)` (`src/main.rs:89-90`, `:176`). The gate could never match.

`02-proprietary-baseline.md` already carried the display explanation and a literal `grep -Fq` on the printed line; this addendum covers the remaining sites, now corrected to the printed literal: `sprints/05-first-green-and-evidence.md`, the sample output in `03-engine-integration-design.md` (which read `atol=1e-05`, a third spelling), and three sites in `04-ci-runner-infra.md`. The two diagnostic prints the integration design cites moved to `src/main.rs:92` and `:106` and are updated.

Exit demonstrated statically, no build and no device: `grep -Fq` on the printed literal accepts a log line holding the real text (exit 0) and rejects a doctored line carrying the old `atol=1e-5` spelling (exit 1). The gates now reproduce the real line, and a doctored line fails.
