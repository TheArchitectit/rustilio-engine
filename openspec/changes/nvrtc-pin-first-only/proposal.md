# Proposal: one first-only pin policy in both NVRTC selection paths

## Why

`RUSTILIO_NVRTC` named two policies. The offline `compile-ptx` command
(`compile_ada_ptx`, `src/cuda.rs:31`) compiled the pin alone and failed if it
did not work. The runtime `select()`
(`src/nvrtc_compat/mod.rs:241`), reached from `Cuda::new` (and from the
multi-toolkit arm of the offline command), pinned the override first and then
advanced through discovered generations after the pin's PTX was rejected. An
operator pin could therefore be silently bypassed at runtime, and nvrtc-sel-02
said only "before discovery" without choosing a policy. That split is the
recorded gap `GAP-DRV-07` (`docs/review-2026/gaps.md:167`), whose exit gate is
one stated policy enforced in both paths with a test.

## What changes

- Adopt one policy: `RUSTILIO_NVRTC`, when set, is the whole candidate set. It
  is the sole attempt, never re-sorted, and discovery is not consulted.
- Apply it in the runtime `select()`: the function branches on `override_path()`
  first; when pinned it calls the selection seam with the attempt list
  `std::slice::from_ref(&pin)` and never calls `candidates()`/`discover()` or
  any loader probe.
- Enforce first-only again at the seam: the private `select_from` takes its
  attempt list from the `pinned` argument whenever it is `Some`, never from the
  caller's slice, so no caller ordering can attempt a discovered candidate
  instead of the pin or advance past a rejected pin.
- Refuse a pinned failure (compile error or device PTX rejection) with an error
  naming the pin, its retained blocker and the fact that discovery was not
  tried.
- Add an always-run `#[cfg(test)]` seam test that proves the policy with fake
  closures, no real NVRTC and no device.
- Restate nvrtc-sel-01 (multi-generation compilation, now scoped to the no-pin
  case) and nvrtc-sel-02 (explicit override, now first-only) in this package's
  spec delta, placed under the owning `nvrtc-generation-selection` capability.

## What does not change

- Unpinned order semantics: newest-first discovery, compiled lazily, the next
  candidate only after the previous PTX is rejected.
- The no-pin `no_usable_ptx` wording and the empty-candidate refusal text are
  byte-identical to before.
- Kernel source, numeric options, architecture selection, the driver probe, the
  CPU path, the published nvrtc-sel-03/04 requirements and every held
  evidence row.
- No device, driver or transfer is run, and no tick is written: the independent
  post-commit audit owns every checkbox.

## Decision references

- **GAP-DRV-07 exit gate** -- one stated policy enforced in both paths with a
  test; this package records the exit on code and does not tick it.
- **D-REV-2** (doubles are fail-closed only) -- the seam test supplies only
  failing or accepting closures to the private seam; it stands in for no
  real-library or device result.

## Capabilities

### Modified Capabilities

- `nvrtc-generation-selection` (package `nvrtc-pin-first-only`): the modified `nvrtc-sel-01` (no-pin scope) and
  `nvrtc-sel-02` (first-only) explicit-override contract, pinned to first-only
  in both the offline and runtime paths.

## Impact

The implementation is in `src/nvrtc_compat/mod.rs` (module doc, `select`, the
private `select_from` seam, `pinned_refusal`, and the `pin_policy_tests`
declaration), the always-run tests in
`src/nvrtc_compat/pin_policy_tests.rs`, and the runtime call-site comment in
`src/cuda.rs`. Everything is statically reviewed only: heavy Rust builds are
paused on this host (page-cache investigation), so no cargo test or build row
was executed and every validation row is `NOT_RUN(builds paused)`. The
companion `driver-offline-preflight` package's 2026-12-25 addendum #3 and the
`docs/review-2026/gaps.md` GAP-DRV-07 entry point here.
