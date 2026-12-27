# Traceability

Requirement IDs `drv-pf-01..12` live in
[`specs/driver-offline-preflight/spec.md`](specs/driver-offline-preflight/spec.md).
This package records the reviewed shape plus the 2026-12-25 NVRTC seam
addendum: every cargo-driven implementation row in [`tasks.md`](tasks.md) is
unchecked (the three inspected rows a post-commit audit ticked are named
there) and
no requirement is verified. The disposition column records the current state; the evidence class
is the class each row would need to close, and no row is closed by plan text.

| Requirement | Task rows | Evidence class needed | Disposition |
| --- | --- | --- | --- |
| drv-pf-01 preflight before CUDA init | extend probing; add entry point; call from entry point before context | measured (`cargo test --locked`) | open |
| drv-pf-02 kernel-driver identity refusal | kernel-driver identity refusal row | measured (offline test) | open |
| drv-pf-03 NVRTC generation selection refusal | NVRTC-generation refusal row | measured (offline test) | open |
| drv-pf-04 explicit pin and fallback decision | NVRTC-pin refusal row; NVRTC-generation refusal row (no-pin/no-generation) | measured (offline test) | open |
| drv-pf-05 unknown or mismatched identity | identity refusal row | measured (offline test) | open |
| drv-pf-06 stage-named refusal error | entry point; four family rows | measured (offline test) | open |
| drv-pf-07 no parity line on refusal | no-parity-line assertion row | measured (offline test) | open |
| drv-pf-08 no device dispatch on refusal | no-dispatch-before-identity proof; entry-point call | measured (offline test) | open |
| drv-pf-09 stale pinned fixture never accepted | stale pinned fixture proof | measured (offline test) | open |
| drv-pf-10 doubles fail-closed only, behind the seam | four forced-negative proofs | measured (`cargo test --locked`) | open |
| drv-pf-11 explicit CUDA never falls back to CPU | no-CPU-fallback proof | measured (offline test) | open |
| drv-pf-12 non-fail-closed stubs and fixtures removed | static inventory; remove/replace | inspected (static inventory then diff) | open |

The post-commit audit corrections recorded below are fixed on code at this
commit. The offline cargo proofs were measured 2026-12-27
(`docs/qa/2026-12-27-driver-offline-preflight.md`: `cargo test --locked
--features cuda` 81 passed, 0 failed, 2 ignored), but no disposition above
changes: the independent audit owns the tick, and the two `#[ignore]`d
real-toolkit compile-success tests remain `NOT_RUN`.

## Named gaps

- **builds-paused -- CLEARED 2026-12-27 (measured).** The earlier record said
  heavy Rust builds were paused on this host (page-cache investigation). That
  is no longer true: `cargo test --locked --features cuda` measured 81 passed,
  0 failed and 2 ignored, and `cargo clippy --locked --all-targets --features
  cuda -- -D warnings` was clean at base
  `b8216611f909d5cee38f103ce96350937f191352`
  (`docs/qa/2026-12-27-driver-offline-preflight.md`). The two `#[ignore]`d
  real-toolkit compile-success tests stay `NOT_RUN` (no NVRTC library), and the
  rows stay open for the independent audit's tick.
- **upstream-drift.** The identity chain for this work is the previous review
  label `526f1d916d6c9eb6f981f4cbe8e168ec9f361e10`, the superseded intermediate
  run-starts `e7edb3195ac005f44141638325e726735cdc3973` and
  `a03e4123f42357c3dded2f2abe719704ac4284ce`, and the G1 review identity
  `107c1110a4d2defad8a6c8e91f38e81ead25d367` recorded in
  `docs/review-2026/g1-platform-review.md` (label, not a pin). A
  `--verify-only --expect` check reported the live upstream tip advancing past
  each earlier identity, so any nvdriver fact at an older SHA is historical and
  invalidated for current use. G0 makes no current nvdriver behaviour claim, so
  this gap does not close any requirement here.
- **device-acceptance-not-in-G0.** Driver acceptance of a compiled PTX is
  observable only after `CudaContext::new` and `ctx.load_module`, i.e. a device
  dispatch. G0 is dispatch-free, so drv-pf-03 covers only the compile refusal;
  the device-acceptance half stays in `Cuda::new` and is not claimed here.
- **nvrtc-discovery-not-behind-seam** -- CLOSED by the 2026-12-25
  implementation. The `NvrtcSources` seam (`src/driver/preflight.rs:39-57`,
  passed at `src/cuda.rs:134-138`) puts NVRTC candidate discovery and compilation
  behind an injectable interface, with `SystemNvrtcSources` as the only
  OS-touching implementation; the NVRTC-pin and NVRTC-generation
  forced-negative rows sit behind it. The rows stay open for the independent
  audit's tick; the seam is implemented and its offline tests were measured.
- **pin-policy-split (GAP-DRV-07)** -- exit implemented on code at this commit;
  proof measured 2026-12-27. The preflight states and enforces the offline
  first-only pin policy, and the runtime `select` now enforces the same policy
  (`src/nvrtc_compat/mod.rs:241-270`, with the first-only attempt list taken from the `pinned` argument at the
  `select_from` seam `:279-314` and the pinned refusal `:319-324`). Its
  companion package [`nvrtc-pin-first-only`](../nvrtc-pin-first-only/proposal.md)
  carries the modified `nvrtc-sel-02` delta and the seam test; the design
  addendum #3 records the exit. The exit is on code and its offline test was measured
  2026-12-27; this package ticks nothing, and the gap record at
  `docs/review-2026/gaps.md:167` now carries a dated status line rather than
  being closed.
- **not-a-device-qualification.** G0 is review-only and offline. It is not G1,
  G2 or G3, satisfies none of D-REV-4's current same-cell nvdriver requirement,
  and a lane-ladder green row is not a plan-ladder PASS.

## Post-commit audit gaps (2026-12-25, corrections recorded)

These survived the independent audit's refutation pass (the two majors) or were
independently re-read at HEAD during the tick pass. The audit escalated them;
the rows below record the implemented corrections. Each correction is fixed on
code at this commit. The offline proofs were measured 2026-12-27
(`docs/qa/2026-12-27-driver-offline-preflight.md`); the two `#[ignore]`d
real-toolkit compile-success tests remain `NOT_RUN`, and the matching rows in
`tasks.md` stay unchecked for the independent audit's tick.

- **preflight-not-on-compile-ptx-path** -- fixed on code at this commit; proof
  measured 2026-12-27. The explicit `compile-ptx` command reaches
  `compile_ada_ptx` (`src/main.rs:415`); the preflight now runs first there
  after the soname anchor (`src/cuda.rs:54-61`), before the pin attempt
  (`src/cuda.rs:63-64`) and the multi-toolkit/no-pin arm that reaches
  `CudaContext::new(0)` (`src/cuda.rs:73`) and `ctx.load_module` through
  `nvrtc_compat::select` (`src/cuda.rs:84-88`). drv-pf-01's "before any CUDA
  initialization" therefore covers that explicit CUDA request too, and the
  design sentence was rewritten to the post-fix truth in the 2026-12-25 #2
  addendum.
- **drv-pf-07-evidence-vacuous** -- fixed on code at this commit; proof
  measured 2026-12-27. `refusals_carry_no_parity_line` asserted on the
  refusal text, but the parity line is stdout (`src/main.rs:176`) and cannot
  appear in an error's Display. A process-level test now drives the built
  binary with an unparseable `RUSTILIO_CUDA_DRIVER` and asserts no `CUDA parity
  PASS` line on stdout or stderr and a non-zero exit. The `compile-ptx` arm
  forces the env parse and names `preflight/driver-identity`; the `check-cuda`
  arm is a process-boundary refusal with no parity line, not a proof of the env
  parse, because `Cuda::new`'s library-presence gate (`src/cuda.rs:108`)
  precedes the preflight on a host without libcuda. The forced refusal is
  fail-closed only (D-REV-2), and the in-process assertion stays as the API
  half.
- **nvrtc-refusal-names-no-path** -- fixed on code at this commit; proof
  measured 2026-12-27. `resolve_nvrtc` now formats the pinned path into the
  pin-stage refusal and each ordered candidate path with its blocker into the
  generation-stage refusal, and variant-forces both to `Error::Backend` through
  `staged_backend`, closing the `staged()` NVRTC variant residual.
- **audit-residuals-2026-12-25** -- partly fixed on code at this commit; proof
  measured 2026-12-27.
  - Fixed: the drv-pf-06s2 coverage overclaim now has an exact stage-prefix
    assertion; the preflight module's spec tag list carries drv-pf-10, drv-pf-11
    and drv-pf-12, so every preflight requirement has a source marker; the
    untested driver-string parse-error arm (a non-empty invalid
    `RUSTILIO_CUDA_DRIVER`) has an always-run test; a fail-closed `DriverNvrtc`
    double pins the `staged_backend` force at both NVRTC stages; the
    `FakeNvrtc` failure text carries no path, so a named path can only come
    from `resolve_nvrtc`; the coverage map names the isolating pin-naming
    test; the ignored discovery test now requires the selected candidate to
    canonicalize to the fixture, so another installed toolkit cannot satisfy
    it; the tests header now states that the in-process doubles are the only
    seam and that discovery's ordering canonicalizes outside it (the process
    observation is in `tests/preflight_bin_test.rs`); and the proof ledger is
    rebuilt for the changed sources.
  - Remaining: the two `#[ignore]`d real-toolkit compile-success tests stay
    `NOT_RUN` (no NVRTC library at `RUSTILIO_NVRTC_FIXTURE`); the process-level
    parity observation and every always-run offline test are measured.

## Staging map

The scenarios' resolution of the two families' overlapping prose is fixed:
parse errors and a known-versus-known mismatch resolve to
`preflight/driver-identity` (drv-pf-02 scenario 1); an unreadable identity and
`Require(Unknown)` resolve to `preflight/identity` (drv-pf-05 scenario 1); a pin
load or compile failure resolves to `preflight/nvrtc-pin`; an empty or
all-failed candidate set resolves to `preflight/nvrtc-generation`. This mirrors
`preflight` and `resolve_nvrtc` in `src/driver/preflight.rs`.

drv-pf-05's `Require(Unknown)` scenario is proven at the `enforce()` level in
`tests/driver.rs`, because `parse_policy` can never construct
`Require(Unknown)` from an environment string and the preflight composes
`enforce` rather than re-deriving the policy check.

## Doubles

No requirement in this package may be closed by a test double. A
`ProbeSources` double proves only a driver-identity refusal; the implemented
`NvrtcSources` seam carries the NVRTC-pin and NVRTC-generation forced-negative
tests, which a double may also only prove fail-closed. No success, parity,
throughput or acceptance row exists in this change; a compile-success proof
runs against a real toolkit, fixture-gated on `RUSTILIO_NVRTC_FIXTURE` with an
`#[ignore = "..."]` attribute.
