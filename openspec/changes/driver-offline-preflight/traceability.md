# Traceability

Requirement IDs `drv-pf-01..12` live in
[`specs/driver-offline-preflight/spec.md`](specs/driver-offline-preflight/spec.md).
This package is the reviewed shape only: every implementation row in
[`tasks.md`](tasks.md) is unchecked and no requirement is implemented or
verified. The disposition column records the current state; the evidence class
is the class each row would need to close, and no row is closed by plan text.

| Requirement | Task rows | Evidence class needed | Disposition |
| --- | --- | --- | --- |
| drv-pf-01 preflight before CUDA init | extend probing; add entry point; call from entry point before context | measured (`cargo test --locked`) | open |
| drv-pf-02 kernel-driver identity refusal | kernel-driver identity refusal row | measured (offline test) | open |
| drv-pf-03 NVRTC generation selection refusal | NVRTC-generation refusal row | measured (offline test) | open |
| drv-pf-04 explicit pin and fallback decision | NVRTC-pin refusal row | measured (offline test) | open |
| drv-pf-05 unknown or mismatched identity | identity refusal row | measured (offline test) | open |
| drv-pf-06 stage-named refusal error | entry point; four family rows | measured (offline test) | open |
| drv-pf-07 no parity line on refusal | no-parity-line assertion row | measured (offline test) | open |
| drv-pf-08 no device dispatch on refusal | no-dispatch-before-identity proof; entry-point call | measured (offline test) | open |
| drv-pf-09 stale pinned fixture never accepted | stale pinned fixture proof | measured (offline test) | open |
| drv-pf-10 doubles fail-closed only, behind the seam | four forced-negative proofs | measured (`cargo test --locked`) | open |
| drv-pf-11 explicit CUDA never falls back to CPU | no-CPU-fallback proof | measured (offline test) | open |
| drv-pf-12 non-fail-closed stubs and fixtures removed | static inventory; remove/replace | inspected (static inventory then diff) | open |

## Named gaps

- **builds-paused.** Heavy Rust builds are paused on this host (page-cache
  investigation). Every cargo-based row is `NOT_RUN(builds paused)` and stays
  open; it is never closed by the existence of this plan.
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
- **nvrtc-discovery-not-behind-seam.** `ProbeSources` covers the driver probe
  only; NVRTC candidate discovery and pin resolution read the environment and
  filesystem and `dlopen` directly. A map-backed `ProbeSources` cannot inject a
  stale pin or an absent generation, so the NVRTC-pin and NVRTC-generation
  forced-negative rows need an injectable candidate seam that this package does
  not add; they stay open against this gap.
- **pin-policy-split (GAP-DRV-07).** The preflight states and enforces the
  offline first-only pin policy; runtime `select` still advances past a rejected
  candidate (`src/nvrtc_compat/mod.rs:246-252`). GAP-DRV-07's exit gate (one
  policy enforced in both paths with a test) is companion work tracked at
  `docs/review-2026/gaps.md:167` and is not closed here; until it closes, the
  two paths diverge and this package records that rather than papering over it.
- **not-a-device-qualification.** G0 is review-only and offline. It is not G1,
  G2 or G3, satisfies none of D-REV-4's current same-cell nvdriver requirement,
  and a lane-ladder green row is not a plan-ladder PASS.

## Doubles

No requirement in this package may be closed by a test double. A
`ProbeSources` double proves only a driver-identity refusal; it cannot reach the
NVRTC-pin or NVRTC-generation surfaces, whose forced-negative rows stay open
against the `nvrtc-discovery-not-behind-seam` gap. No success, parity,
throughput or acceptance row exists in this change.
