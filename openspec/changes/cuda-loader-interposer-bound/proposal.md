# Proposal: bound the global CUDA loader interposer to one name

## Why

The process exports a global, `#[unsafe(no_mangle)]` `dlopen`
(`src/cuda_soname.rs:87-93`) so an unversioned `libcuda.so` lookup binds the
real driver soname `libcuda.so.1`. Global symbol interposition is not proven
non-exploitable: any in-process `dlopen("libcuda.so")` is redirected, and the
link anchor (`src/cuda_soname.rs:121-123`) must stay live or the interposition
vanishes with no diagnostic. The recorded gap `GAP-DRV-09`
(`docs/review-2026/gaps.md:180`) requires the exposure be **bounded and
documented** -- explicitly not "no exploit found" -- with a test that
enumerates the interposer's effect and shows only the intended name changes.

## What changes

- Carry a `# Bound` module-doc section (`src/cuda_soname.rs:13-41`) stating the
  exact limits read from the code: only the byte-exact final path component
  `libcuda.so` is redirected; the rewrite changes only that component to
  `libcuda.so.1` with the prefix copied byte-for-byte; the original name is
  retried when the alias open fails; `flags` and a null filename are forwarded
  unchanged; no other symbol is interposed; the anchor requirement stands.
- Add an always-run `#[cfg(test)]` module (`src/cuda_soname_tests.rs`, declared at `src/cuda_soname.rs:125-127`) that
  enumerates the decision surface from the real rule:
  `driver_alias_decision_table_covers_exact_name_and_near_misses` (the intended
  change for bare and path spellings, prefix-only behaviour, and pass-through for
  every named near miss and the empty/trailing-slash cases),
  `driver_alias_preserves_the_directory_prefix_and_other_bytes` (only the final
  component changes), `interposer_forwards_the_alias_first_then_the_original_name`
  (the real forward against recording loaders: alias first with the caller's
  flags, original retried on failure, near miss direct, null forwarded), and
  `anchor_call_sites_remain_at_the_cuda_entry_points` (a source assertion on
  both `src/cuda.rs` references), and `exactly_one_symbol_is_interposed` (one
  `#[unsafe(no_mangle)]` export, no `export_name`).
- Remove the duplicated alias table from `src/cuda.rs` and leave a two-line
  pointer comment (`src/cuda.rs:420-421`) at the test module that now owns it.
- State the bound as one requirement, `drv-sel-07`, in this package's spec
  delta under the owning `cuda-driver-selection` capability (`alternate-driver-support`).

## What does not change

- The interposition's behaviour: the same one name redirects and everything else
  forwards, byte-for-byte as before this change.
- Every other loader consumer (NVRTC and the rest): all pass through the same
  forward path measured by the near-miss rows.
- The link anchor and its call sites in `src/cuda.rs` (`:32`, `:82`).
- No device, driver, transfer or build is run, and no tick is written: the
  independent post-commit audit owns every checkbox.

## Decision references

- **GAP-DRV-09 exit gate** -- a test that enumerates the interposer's effect and
  shows only the intended name changes; the exposure is bounded and documented.
  This package records the exit on code and does not tick it.
- **D-REV-2** (doubles are fail-closed only) -- the recording loader double
  stands in for the forward's control flow only; it makes no library-load,
  success, parity or device claim, and the alias-open failure it simulates is
  the negative path that must keep forwarding faithfully.

## Capabilities

### Added Capabilities

- `cuda-driver-selection` (package `cuda-loader-interposer-bound`): one added
  requirement `drv-sel-07` bounding the global `dlopen` interposition to the
  exact unversioned `libcuda.so` spelling, forwarding everything else unchanged
  and enumerating it by an always-run test.

## Impact

The implementation is in `src/cuda_soname.rs` (the `# Bound` module doc, the
`driver_soname_alias` helper, the interposed `dlopen`, `anchor`, and the
`tests` module). Everything is statically reviewed only: heavy Rust builds are
paused on this host (page-cache investigation), so no cargo test or build row
was executed and every validation row is `NOT_RUN(builds paused)`. The
companion `driver-offline-preflight` package's 2026-12-25 addendum #4 and the
`docs/review-2026/gaps.md` GAP-DRV-09 status line point here.
