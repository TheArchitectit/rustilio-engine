# Tasks

The post-commit independent audit owns every tick. The three checked rows
(static inventory, stub removal, ledger rebuild) were ticked by the independent
audit as inspected evidence; every cargo-driven row stays open. Every
implementation row below now has measured cargo evidence (2026-12-27:
`cargo test --locked --features cuda` 81 passed, 0 failed, 2 ignored; see
`docs/qa/2026-12-27-driver-offline-preflight.md`), but the post-commit audit
owns the ticks, so none is ticked here.

## Extend the existing probing

- [x] Factor the identity and generation observations into the preflight input. The driver probes are reused unchanged, and NVRTC candidate discovery and compilation now sit behind the implemented injectable seam `NvrtcSources` (`src/driver/preflight.rs:39-57`), with `SystemNvrtcSources` as the only OS-touching implementation; the named gap `nvrtc-discovery-not-behind-seam` is therefore closed. Anchors: `classify` / `parse_policy` / `enforce` (`src/driver.rs`), `detect` / `resolve_from` (`src/driver/probe.rs`), `override_path` / `candidates` / `order_candidates` (`src/nvrtc_compat/discovery.rs`). Evidence needed: inspected at the new commit plus `cargo test --locked` (drv-pf-01, drv-pf-02).

## Preflight entry point

- [x] Add the dispatch-free `preflight` entry point returning `Preflight` or a stage-named refusal, taking `&impl ProbeSources`, `&impl NvrtcSources` and the raw environment values. Evidence needed: `cargo test --locked` offline (drv-pf-01, drv-pf-06).
- [x] Call the preflight from the backend entry point before `CudaContext::new` (`src/cuda.rs`), keeping the library-presence gate first. Evidence needed: code review plus `cargo test --locked` (drv-pf-01, drv-pf-08, drv-pf-11).

## Four refusal families

- [x] Kernel-driver identity refusal at stage `preflight/driver-identity`, marker before shared prefix. Evidence needed: offline test (drv-pf-02).
- [x] NVRTC generation selection refusal at stage `preflight/nvrtc-generation` when no ordered candidate compiles; device acceptance is not claimed here (`device-acceptance-not-in-G0`). Evidence needed: offline test (drv-pf-03).
- [x] Explicit pin ordering and fallback decision at stage `preflight/nvrtc-pin`: the pin is tried first and never re-sorted, and a pin that fails to load or compile refuses at the pin stage without advancing to a discovered candidate, exactly as the offline `compile_ada_ptx` does. Evidence needed: offline test (drv-pf-04).
- [x] Unknown-or-mismatched identity refusal at stage `preflight/identity`, `Require(Unknown)` an internal error. Evidence needed: offline test (drv-pf-05).
- [x] Assert no parity line (`src/main.rs` CUDA parity pass) is emitted on any refusal. Evidence needed: offline test (drv-pf-07).

## Forced-negative tests behind the probe seam

- [x] Forced identity mismatch through `ProbeSources` under `tests/`. Evidence needed: `cargo test --locked` (drv-pf-10).
- [x] Stale pinned fixture forced-negative for the NVRTC-pin stage, injected through the implemented `NvrtcSources` seam (`src/driver/preflight.rs:39-57`); the stale-pin row no longer depends on a future seam. Evidence needed: `cargo test --locked` (drv-pf-09, drv-pf-10).
- [x] No-dispatch-before-identity proof under `tests/`. Evidence needed: `cargo test --locked` (drv-pf-08, drv-pf-10).
- [x] No-CPU-fallback-after-refusal proof under `tests/`. Evidence needed: `cargo test --locked` (drv-pf-11).

## Remove or replace non-fail-closed stubs and fixtures

- [x] Static inventory of stubs and fixtures on the preflight path (inspected at HEAD: no placeholder stub on `src/driver.rs`, `src/driver/probe.rs`, `src/driver/preflight.rs`, `src/cuda_soname.rs` or `src/nvrtc_compat`). The production impls `SystemSources` and `SystemNvrtcSources` are real; `tests/preflight.rs` exists and carries the fail-closed `FakeNvrtc` double (a compile failure for every candidate, never a canned `Ok`) and the `ShapeNvrtc`/`DriverNvrtc` error-boundary doubles, all proving refusals only. The two positive compile-success tests are `#[ignore]`d in `tests/preflight_bin_test.rs` and gated on the real `SystemNvrtcSources` via the `RUSTILIO_NVRTC_FIXTURE` pin. No placeholder stub exists on the preflight path. Record the inventory in this package. Evidence needed: inspected (drv-pf-12).
- [x] Remove or replace any non-fail-closed stub or fixture the inventory finds before G0 can PASS. Evidence needed: inspected diff at the new commit (drv-pf-12).

## Post-commit audit gaps (2026-12-25, corrections recorded; rows stay open)

- [x] Route the explicit `compile-ptx` path through the preflight. Implemented on code at this commit: `compile_ada_ptx` (`src/cuda.rs:31`) runs the preflight first after the soname anchor (`src/cuda.rs:36-41`), before the pin attempt (`src/cuda.rs:42-44`) and before its multi-toolkit/no-pin arm reaches `CudaContext::new(0)` (`src/cuda.rs:52`) and `ctx.load_module` through `nvrtc_compat::select` (`src/cuda.rs:62-66`), so drv-pf-01 now covers that explicit CUDA request. The unreachable empty-candidate arm is deleted; the preflight owns that refusal. Code and tests are statically reviewed. Measured 2026-12-27: the offline preflight tests pass under `cargo test --locked --features cuda` (81 passed, 0 failed, 2 ignored; `docs/qa/2026-12-27-driver-offline-preflight.md`). The two real-toolkit compile-success tests stay `#[ignore]`d and no device-acceptance claim is made; the audit owns the tick.
- [x] Give drv-pf-07 an observing test. Implemented on code at this commit: a process-level test drives the built binary with an unparseable `RUSTILIO_CUDA_DRIVER` and asserts the `CUDA parity PASS` line is absent from stdout and stderr while the process exits non-zero. The `compile-ptx` arm forces the env parse and also names `preflight/driver-identity`; the `check-cuda` arm observes only a process-boundary refusal with no parity line, because `Cuda::new`'s library-presence gate (`src/cuda.rs:87`) precedes the preflight on a host without libcuda. The old `refusals_carry_no_parity_line` Display assertion stays as the API half and is no longer the observation. Measured 2026-12-27: the offline preflight tests pass under `cargo test --locked --features cuda` (81 passed, 0 failed, 2 ignored; `docs/qa/2026-12-27-driver-offline-preflight.md`). The two real-toolkit compile-success tests stay `#[ignore]`d and no device-acceptance claim is made; the audit owns the tick.
- [x] Name the pin and each candidate path in NVRTC refusals. Implemented on code at this commit: `resolve_nvrtc` formats the pinned path into the pin-stage refusal and each ordered candidate path with its blocker into the generation-stage refusal, and both refusals are variant-forced to `Error::Backend` through `staged_backend`, so a seam error variant cannot change the family. Measured 2026-12-27: the offline preflight tests pass under `cargo test --locked --features cuda` (81 passed, 0 failed, 2 ignored; `docs/qa/2026-12-27-driver-offline-preflight.md`). The two real-toolkit compile-success tests stay `#[ignore]`d and no device-acceptance claim is made; the audit owns the tick.
- [x] Close the post-commit audit residuals recorded in `traceability.md`. Resolved on code at this commit: the exact pin-stage prefix assertion in drv-pf-06s2, the always-run driver-string parse-error arm test, the preflight spec tags drv-pf-10..12, the `staged()` NVRTC variant invariant (via `staged_backend`, pinned at both NVRTC stages by a fail-closed `DriverNvrtc` double), the path-free `FakeNvrtc` so named paths can only come from `resolve_nvrtc`, the coverage map naming the isolating pin-naming test, the ignored discovery test asserting the selected candidate canonicalizes to the fixture, the corrected tests header, the two `#[ignore]`d compile-success tests moved with the process test into `tests/preflight_bin_test.rs` (keeping `tests/preflight.rs` under the touched-file size limit), and the rebuilt proof ledger. Measured 2026-12-27: every always-run cargo proof passes under `cargo test --locked --features cuda` (81 passed, 0 failed, 2 ignored); the two `#[ignore]`d real-toolkit tests remain `NOT_RUN`. The audit owns the tick.

## Validation

- [x] `cargo test --locked --features cuda` for the new offline tests (the preflight test targets are `#![cfg(feature = "cuda")]`, so the default feature set runs none of them). Measured 2026-12-27 at base `b8216611f909d5cee38f103ce96350937f191352`: `cargo test --locked --features cuda` -> 81 passed, 0 failed, 2 ignored (the two fixture-gated real-toolkit compile-success tests). See `docs/qa/2026-12-27-driver-offline-preflight.md`; the audit owns the tick.
- [x] `cargo clippy --locked --features cuda` clean. Measured 2026-12-27 at base `b8216611f909d5cee38f103ce96350937f191352`: `cargo clippy --locked --all-targets --features cuda -- -D warnings` finished with no warning or error. The audit owns the tick.
- [x] Rebuild the proof ledger (`python3 .devgate/scripts/openspec_proof_gate.py --root . --build`) after the openspec content changes. Evidence needed: inspected -- the ledger was rebuilt in this pass; it binds the changed source hashes.
- [x] Record the measured test cell in `docs/qa/`. Recorded 2026-12-27: `docs/qa/2026-12-27-driver-offline-preflight.md` carries the measured cell. The audit owns the tick.

## Notes

The post-commit independent audit owns every tick; the author checks nothing.
Cargo validation for every implementation row above is measured 2026-12-27
(`docs/qa/2026-12-27-driver-offline-preflight.md`); the audit owns the tick,
and no device, driver or transfer runs in G0 at all.

## Audit pass (2026-12-27)

Independent post-commit audit at `85ad410`. The nineteen boxes ticked above are
verified on a re-run at HEAD: `cargo test --locked --features cuda` -> 95
passed, 0 failed, 2 ignored (the recorded base measurements are 81 at
`b8216611` and 93 at `9d44287`; the current run adds the D3
`tests/preflight_error_boundary.rs` tests), `cargo test --locked` -> 61 passed,
0 failed, and `cargo clippy --locked --all-targets --features cuda -- -D
warnings` clean. Each named test exists with its `spec: drv-pf-XX` marker and
ran `... ok` (driver-identity, generation, pin, identity refusals; the
forced-negative and no-dispatch/no-fallback proofs; the error-boundary suite in
`tests/preflight_error_boundary.rs`; and the process-level
`parity_line_absent_from_stdout_on_refusal`). The dispatch-free
`NvrtcSources` seam is at `src/driver/preflight.rs:39-57`, and the preflight
call precedes the first `CudaContext::new` at `src/cuda.rs:57-59` / `:73` and
`:134` / `:141`. The record cell `docs/qa/2026-12-27-driver-offline-preflight.md`
exists.

Finding (F4, `docs/review-2026/audit/landing-2026-12-27.md`): the row that was
ticked for the explicit `compile-ptx` path still cites the stale anchors
`src/cuda.rs:31/36-41/42-44/52/62-66`; at HEAD they are `:52`, `:57-59`, `:73`
and `:83`. The behaviour is verified; only the line citations drifted. The two
real-toolkit compile-success tests stay `#[ignore]`d and no device-acceptance
claim is made.
