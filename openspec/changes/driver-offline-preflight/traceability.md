# Traceability

Requirement IDs `drv-pf-01..12` live in
[`specs/driver-offline-preflight/spec.md`](specs/driver-offline-preflight/spec.md).
This package records the reviewed shape plus the 2026-12-25 NVRTC seam
addendum: every implementation row in [`tasks.md`](tasks.md) is unchecked and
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
- **nvrtc-discovery-not-behind-seam** -- CLOSED by the 2026-12-25
  implementation. The `NvrtcSources` seam (`src/driver/preflight.rs:39-57`,
  passed at `src/cuda.rs:87`) puts NVRTC candidate discovery and compilation
  behind an injectable interface, with `SystemNvrtcSources` as the only
  OS-touching implementation; the NVRTC-pin and NVRTC-generation
  forced-negative rows sit behind it. The rows stay open because builds are
  paused, not because the seam is missing.
- **pin-policy-split (GAP-DRV-07).** The preflight states and enforces the
  offline first-only pin policy; runtime `select` still advances past a rejected
  candidate (`src/nvrtc_compat/mod.rs:246-252`). GAP-DRV-07's exit gate (one
  policy enforced in both paths with a test) is companion work tracked at
  `docs/review-2026/gaps.md:167` and is not closed here; until it closes, the
  two paths diverge and this package records that rather than papering over it.
- **not-a-device-qualification.** G0 is review-only and offline. It is not G1,
  G2 or G3, satisfies none of D-REV-4's current same-cell nvdriver requirement,
  and a lane-ladder green row is not a plan-ladder PASS.

## Post-commit audit gaps (2026-12-25, open)

These survived the independent audit's refutation pass (the two majors) or were
independently re-read at HEAD during the tick pass. Code and tests are not
patched by the audit; each is an open row in `tasks.md`.

- **preflight-not-on-compile-ptx-path (code defect, open).** The explicit
  `compile-ptx` command reaches `compile_ada_ptx` (`src/main.rs:415`), and its
  multi-toolkit/no-pin arm calls `CudaContext::new(0)` (`src/cuda.rs:43`) and
  `ctx.load_module` through `nvrtc_compat::select` (`src/cuda.rs:53-57`) with no
  preflight call and no `RUSTILIO_CUDA_DRIVER` enforcement. drv-pf-01's "before
  any CUDA initialization" and the design's "before any `CudaContext::new`" were
  false for that explicit CUDA request until the design sentence was qualified
  in this pass.
- **drv-pf-07-evidence-vacuous (test defect, open).**
  `refusals_carry_no_parity_line` (`tests/preflight.rs:309-332`) asserts on the
  refusal text, but the parity line is stdout (`src/main.rs:176`) and cannot
  appear in an error's Display, so no always-run test observes drv-pf-07.
- **nvrtc-refusal-names-no-path (code defect, open).** `resolve_nvrtc`
  (`src/driver/preflight.rs:142-167`) pushes each generation failure as bare
  `err.to_string()` and does not format the pin path into the pin refusal, so
  the "naming the pin" and "naming each candidate's blocker" clauses of
  drv-pf-04 and drv-pf-03 depend on the injected seam's error text.
- **audit-residuals-2026-12-25 (minor, open).**
  - `tests/preflight.rs:23` (drv-pf-06s2) credits
    `real_pin_compiles_to_pinned_selection` with checking the pin stage, but it
    is the `#[ignore]`d compile-success test and produces no refusal; the
    always-run pin test uses `contains(STAGE_NVRTC_PIN)`, not an exact stage
    prefix.
  - `tests/preflight.rs:433-456` asserts only that the fixture is visible to
    discovery; `order_candidates` may select another installed toolkit, so the
    "gated on the recorded toolkit" wording overstates the evidence.
  - `staged()` (`src/driver/preflight.rs:169-177`) preserves `Error::Driver` at
    the NVRTC stages, while the invariant at `:103-105` says NVRTC failures are
    `Error::Backend`.
  - `order_candidates` canonicalizes on the host filesystem outside the
    `NvrtcSources` seam (`src/nvrtc_compat/discovery.rs:93` via
    `src/driver/preflight.rs:150`); the design discloses this at `:36-37` but
    `tests/preflight.rs:37-38` still calls the doubles the only I/O seam.
  - the preflight module's spec tag list stops at drv-pf-09
    (`src/driver/preflight.rs:14-15`), so the rebuilt ledger maps drv-pf-10..12
    to zero sources.
  - an invalid non-empty `RUSTILIO_CUDA_DRIVER` string (the `parse_policy`
    error arm) has no always-run test; `non_utf8_driver_value` covers only
    `VarError::NotUnicode`.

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
