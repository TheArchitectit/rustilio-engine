# Tasks

No box is checked. This package is the reviewed shape only; the post-commit
independent audit owns every tick. Every implementation row below is gated on
cargo evidence that is `NOT_RUN` while heavy Rust builds are paused on this host
(page-cache investigation), so no row may be completed because a plan exists.

## Extend the existing probing

- [ ] Factor the identity and generation observations into the preflight input. The driver probes are reused unchanged, and NVRTC candidate discovery and compilation now sit behind the implemented injectable seam `NvrtcSources` (`src/driver/preflight.rs:39-57`), with `SystemNvrtcSources` as the only OS-touching implementation; the named gap `nvrtc-discovery-not-behind-seam` is therefore closed. Anchors: `classify` / `parse_policy` / `enforce` (`src/driver.rs`), `detect` / `resolve_from` (`src/driver/probe.rs`), `override_path` / `candidates` / `order_candidates` (`src/nvrtc_compat/discovery.rs`). Evidence needed: inspected at the new commit plus `cargo test --locked` (drv-pf-01, drv-pf-02).

## Preflight entry point

- [ ] Add the dispatch-free `preflight` entry point returning `Preflight` or a stage-named refusal, taking `&impl ProbeSources`, `&impl NvrtcSources` and the raw environment values. Evidence needed: `cargo test --locked` offline (drv-pf-01, drv-pf-06).
- [ ] Call the preflight from the backend entry point before `CudaContext::new` (`src/cuda.rs`), keeping the library-presence gate first. Evidence needed: code review plus `cargo test --locked` (drv-pf-01, drv-pf-08, drv-pf-11).

## Four refusal families

- [ ] Kernel-driver identity refusal at stage `preflight/driver-identity`, marker before shared prefix. Evidence needed: offline test (drv-pf-02).
- [ ] NVRTC generation selection refusal at stage `preflight/nvrtc-generation` when no ordered candidate compiles; device acceptance is not claimed here (`device-acceptance-not-in-G0`). Evidence needed: offline test (drv-pf-03).
- [ ] Explicit pin ordering and fallback decision at stage `preflight/nvrtc-pin`: the pin is tried first and never re-sorted, and a pin that fails to load or compile refuses at the pin stage without advancing to a discovered candidate, exactly as the offline `compile_ada_ptx` does. Evidence needed: offline test (drv-pf-04).
- [ ] Unknown-or-mismatched identity refusal at stage `preflight/identity`, `Require(Unknown)` an internal error. Evidence needed: offline test (drv-pf-05).
- [ ] Assert no parity line (`src/main.rs` CUDA parity pass) is emitted on any refusal. Evidence needed: offline test (drv-pf-07).

## Forced-negative tests behind the probe seam

- [ ] Forced identity mismatch through `ProbeSources` under `tests/`. Evidence needed: `cargo test --locked` (drv-pf-10).
- [ ] Stale pinned fixture forced-negative for the NVRTC-pin stage, injected through the implemented `NvrtcSources` seam (`src/driver/preflight.rs:39-57`); the stale-pin row no longer depends on a future seam. Evidence needed: `cargo test --locked` (drv-pf-09, drv-pf-10).
- [ ] No-dispatch-before-identity proof under `tests/`. Evidence needed: `cargo test --locked` (drv-pf-08, drv-pf-10).
- [ ] No-CPU-fallback-after-refusal proof under `tests/`. Evidence needed: `cargo test --locked` (drv-pf-11).

## Remove or replace non-fail-closed stubs and fixtures

- [x] Static inventory of stubs and fixtures on the preflight path (inspected at HEAD: no placeholder stub on `src/driver.rs`, `src/driver/probe.rs`, `src/driver/preflight.rs`, `src/cuda_soname.rs` or `src/nvrtc_compat`). The production impls `SystemSources` and `SystemNvrtcSources` are real; `tests/preflight.rs` exists and carries the fail-closed `FakeNvrtc` double (a compile failure for every candidate, never a canned `Ok`) and a `ShapeNvrtc` error-boundary double, all proving refusals only. The two positive compile-success tests there are `#[ignore]`d and gated on the real `SystemNvrtcSources` via the `RUSTILIO_NVRTC_FIXTURE` pin. No placeholder stub exists on the preflight path. Record the inventory in this package. Evidence needed: inspected (drv-pf-12).
- [x] Remove or replace any non-fail-closed stub or fixture the inventory finds before G0 can PASS. Evidence needed: inspected diff at the new commit (drv-pf-12).

## Post-commit audit gaps (2026-12-25, open)

- [ ] Route the explicit `compile-ptx` path through the preflight. `compile_ada_ptx` (`src/cuda.rs:31-61`), reached from `src/main.rs:415`, calls `CudaContext::new(0)` (`src/cuda.rs:43`) and `ctx.load_module` through `nvrtc_compat::select` (`src/cuda.rs:53-57`) in its multi-toolkit/no-pin arm with no preflight and no `RUSTILIO_CUDA_DRIVER` enforcement, so drv-pf-01 is false for that explicit CUDA request. Named gap `preflight-not-on-compile-ptx-path`; code is not patched by the audit. Evidence needed: code change plus `cargo test --locked` -- NOT_RUN(builds paused: page-cache investigation).
- [ ] Give drv-pf-07 an observing test. `refusals_carry_no_parity_line` (`tests/preflight.rs:309-332`) asserts `!err.to_string().contains("CUDA parity PASS")`, but the parity line is a `println!` on stdout (`src/main.rs:176`) and cannot appear in an error's Display, so the assertion cannot observe the scenario. Named gap `drv-pf-07-evidence-vacuous`. Evidence needed: process/CLI stdout assertion plus `cargo test --locked` -- NOT_RUN(builds paused: page-cache investigation).
- [ ] Name the pin and each candidate path in NVRTC refusals. `resolve_nvrtc` (`src/driver/preflight.rs:142-167`) pushes bare `err.to_string()` for generation failures and formats no pin into the pin refusal, so drv-pf-03's "naming each candidate's blocker" and drv-pf-04's "naming the pin" rest on the seam's error text. Named gap `nvrtc-refusal-names-no-path`. Evidence needed: code change plus `cargo test --locked` -- NOT_RUN(builds paused: page-cache investigation).
- [ ] Close the post-commit audit residuals recorded in `traceability.md`: the drv-pf-06s2 coverage overclaim, the fixture-visibility gap in the ignored discovery test, the `staged()` NVRTC variant invariant, the out-of-seam canonicalize wording, the drv-pf-10..12 spec-tag coverage, and the untested driver-string parse-error arm. Named gap `audit-residuals-2026-12-25`. Evidence needed: inspected corrections plus the affected tests -- NOT_RUN(builds paused: page-cache investigation).

## Validation

- [ ] `cargo test --locked` for the new offline tests. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).
- [ ] `cargo clippy --locked` clean. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).
- [ ] Record the measured test cell in `docs/qa/`. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).

## Notes

The post-commit independent audit owns every tick; the author checks nothing.
Cargo validation for every implementation row above is NOT_RUN(builds paused)
until heavy builds resume, and no device, driver or transfer runs in G0 at all.
