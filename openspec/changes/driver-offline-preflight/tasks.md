# Tasks

The post-commit independent audit owns every tick. Six boxes are checked, all
written by the independent audits: three on inspected evidence (static
inventory, stub removal, ledger rebuild) and three on the measured cell (the
offline test matrix, clippy, and the cell record — the 2026-12-26 tick write). The cargo-evidence pause is over as of
2026-12-26: the recorded 1.100.1 toolchain ran the full matrix on this host
(77 passed / 0 failed / 2 ignored, clippy both forms clean, fmt clean), and the
measured cell is recorded in `docs/qa/2026-12-26-g0-cargo-cell.md`; the current
toolchain is Rust `1.101.0` and this matrix has not been re-run under it. The rows
whose Evidence lines 7140fab rewrote carry measured dispositions; the other
implementation rows keep their `Evidence needed:` text until the independent
audit closes them. The ticks are the audit's to write.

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

- [x] Static inventory of stubs and fixtures on the preflight path (inspected at HEAD: no placeholder stub on `src/driver.rs`, `src/driver/probe.rs`, `src/driver/preflight.rs`, `src/cuda_soname.rs` or `src/nvrtc_compat`). The production impls `SystemSources` and `SystemNvrtcSources` are real; `tests/preflight.rs` exists and carries the fail-closed `FakeNvrtc` double (a compile failure for every candidate, never a canned `Ok`) and the `ShapeNvrtc`/`DriverNvrtc` error-boundary doubles, all proving refusals only. The two positive compile-success tests are `#[ignore]`d in `tests/preflight_bin_test.rs` and gated on the real `SystemNvrtcSources` via the `RUSTILIO_NVRTC_FIXTURE` pin. No placeholder stub exists on the preflight path. Record the inventory in this package. Evidence needed: inspected (drv-pf-12).
- [x] Remove or replace any non-fail-closed stub or fixture the inventory finds before G0 can PASS. Evidence needed: inspected diff at the new commit (drv-pf-12).

## Post-commit audit gaps (2026-12-25, corrections recorded; rows stay open)

- [ ] Route the explicit `compile-ptx` path through the preflight. Implemented on code at this commit: `compile_ada_ptx` (`src/cuda.rs:31`) runs the preflight first after the soname anchor (`src/cuda.rs:36-41`), before the pin attempt (`src/cuda.rs:42-44`) and before its multi-toolkit/no-pin arm reaches `CudaContext::new(0)` (`src/cuda.rs:52`) and `ctx.load_module` through `nvrtc_compat::select` (`src/cuda.rs:62-66`), so drv-pf-01 now covers that explicit CUDA request. The unreachable empty-candidate arm is deleted; the preflight owns that refusal. Code and tests are statically reviewed. Evidence: measured 2026-12-26 — the full matrix including the `preflight` targets runs green on the recorded toolchain (`docs/qa/2026-12-26-g0-cargo-cell.md`).
- [ ] Give drv-pf-07 an observing test. Implemented on code at this commit: a process-level test drives the built binary with an unparseable `RUSTILIO_CUDA_DRIVER` and asserts the `CUDA parity PASS` line is absent from stdout and stderr while the process exits non-zero. The `compile-ptx` arm forces the env parse and also names `preflight/driver-identity`; the `check-cuda` arm observes only a process-boundary refusal with no parity line, because `Cuda::new`'s library-presence gate (`src/cuda.rs:87`) precedes the preflight on a host without libcuda. The old `refusals_carry_no_parity_line` Display assertion stays as the API half and is no longer the observation. Evidence: measured 2026-12-26 — `preflight_bin_test`'s process test passes in the matrix run (`docs/qa/2026-12-26-g0-cargo-cell.md`).
- [ ] Name the pin and each candidate path in NVRTC refusals. Implemented on code at this commit: `resolve_nvrtc` formats the pinned path into the pin-stage refusal and each ordered candidate path with its blocker into the generation-stage refusal, and both refusals are variant-forced to `Error::Backend` through `staged_backend`, so a seam error variant cannot change the family. Evidence: measured 2026-12-26 — the pin-naming tests pass in the matrix run (`docs/qa/2026-12-26-g0-cargo-cell.md`).
- [ ] Close the post-commit audit residuals recorded in `traceability.md`. Resolved on code at this commit: the exact pin-stage prefix assertion in drv-pf-06s2, the always-run driver-string parse-error arm test, the preflight spec tags drv-pf-10..12, the `staged()` NVRTC variant invariant (via `staged_backend`, pinned at both NVRTC stages by a fail-closed `DriverNvrtc` double), the path-free `FakeNvrtc` so named paths can only come from `resolve_nvrtc`, the coverage map naming the isolating pin-naming test, the ignored discovery test asserting the selected candidate canonicalizes to the fixture, the corrected tests header, the two `#[ignore]`d compile-success tests moved with the process test into `tests/preflight_bin_test.rs` (keeping `tests/preflight.rs` under the touched-file size limit), and the rebuilt proof ledger. Evidence: measured 2026-12-26 -- every residual's
always-run test runs in the green matrix; the two `#[ignore]`d real-toolkit
tests are measured separately in the cell, and the discovery test binds a
single-toolkit cell (`docs/qa/2026-12-26-g0-cargo-cell.md`).

## Validation

- [x] `cargo test --locked --features cuda` for the new offline tests (the preflight test targets are `#![cfg(feature = "cuda")]`, so the default feature set runs none of them). Evidence: measured 2026-12-26 at the cell head -- 77 passed / 0 failed / 2 ignored across the matrix, including the preflight targets; the 2 ignored real-toolkit tests are measured separately in `docs/qa/2026-12-26-g0-cargo-cell.md`.
- [x] `cargo clippy --locked --features cuda` clean. Evidence: measured 2026-12-26 -- clean, and the CI-shaped `--all-targets -- -D warnings` form is clean as well.
- [x] Rebuild the proof ledger (`python3 .devgate/scripts/openspec_proof_gate.py --root . --build`) after the openspec content changes. Evidence needed: inspected -- the ledger was rebuilt in this pass; it binds the changed source hashes.
- [x] Record the measured test cell in `docs/qa/`. Evidence: measured 2026-12-26 -- the cell is `docs/qa/2026-12-26-g0-cargo-cell.md`.

## Re-adjudication (2026-12-26) — cargo pause over, table states re-derived

With the full matrix measured on the recorded toolchain
(`docs/qa/2026-12-26-g0-cargo-cell.md`), the closure table in
`specs/driver-offline-preflight/spec.md` was re-derived row by row. No box in
this file is ticked by this section; the only code change it rests on is
`fc5c09d` (interposer recorder serialization, outside this package's files) and
the mechanical rustfmt commit `0de3b73`.

- drv-pf-01 stays PARTIAL: the matrix runs, but neither scenario has a test
  asserting the preflight-before-CUDA-init ordering or absence of init after a
  refusal — structural review only. The missing ordering test is the tracked
  follow-up; it needs an addendum and a test row before any tick.
- drv-pf-02 DONE — 16/16 `tests/preflight.rs` green.
- drv-pf-03 DONE — doubles green; real-toolkit compile-success measured against
  CUDA 13.1 (both `#[ignore]`d tests) and CUDA 12.4 (pin test). The discovery
  test's fixture-equals-selected assertion fails on this two-toolkit host with a
  12.4 fixture because discovery selects 13.1.115 — recorded as a host
  conditionality of the ignored test, not as a product failure and not worked
  around.
- drv-pf-04 DONE — the pin test passes with both installed toolkits pinned.
- drv-pf-05/06/07/09/10/11 DONE — their named tests run green in the matrix;
  the structural-review halves the table already names stay structural.
- drv-pf-08 DONE — unchanged; the coverage map's structural half stays so.
- drv-pf-12 RECORD — inspection evidence, unchanged.

The two rows this section changes in the table (01's stale pause reason, 03/04's
"needs a real toolkit host") are prose only; their states stand as written.

## Notes

The post-commit independent audit owns every tick; the author checks nothing.
Cargo validation for the rows whose evidence was re-derived above is measured
at the cell head (2026-12-26, `docs/qa/2026-12-26-g0-cargo-cell.md`); the
untouched implementation rows keep their `Evidence needed:` text. No device,
driver or transfer runs in G0 at all.

### Tick write (2026-12-26)

The independent post-commit audit cycle over `7140fab..ba670b8` (audits of
`fc5c09d`/`0de3b73`/`7140fab`, `34cd629`, `3adfad2`, `f5f50f3`, `adcb428`,
`ba670b8`) justified the three validation-row ticks above on the measured cell
`docs/qa/2026-12-26-g0-cargo-cell.md` (matrix 77 passed / 0 failed / 2 ignored;
clippy both forms clean; fmt clean; the post-split re-measure at `34cd629` and
its corrections). No implementation row and no drv-pf-01 row was ticked.
