# Tasks

No box is checked. This package implements and re-documents the bounded loader
interposition in this wave; the post-commit independent audit owns every tick.
Heavy Rust builds are paused on this host (page-cache investigation), so no
cargo-driven proof was executed and no row may be closed by plan text.

## Bound the interposition

- [x] Add the `# Bound` module-doc section stating the limits read from the code: only the byte-exact final path component `libcuda.so` redirects; the rewrite is path-preserving to `libcuda.so.1`; the original name is retried on an alias-open failure; `flags` and a null filename are forwarded; no other symbol is interposed; the anchor requirement stands with a source test pinning its call sites. Implemented on code at `src/cuda_soname.rs:13-40`; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Remove the duplicated alias table from `src/cuda.rs` and leave a two-line pointer comment at the owning test module (`src/cuda.rs:420-421`). Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Split the interposer so the forward is testable: `interposed_open` (`src/cuda_soname.rs:97-115`) takes the real loader as a function pointer; the exported `dlopen` (`:87-92`) only resolves it and delegates. Behaviour unchanged. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).

## Enumerate the bound with an always-run test

- [x] Add `driver_alias_decision_table_covers_exact_name_and_near_misses` (`src/cuda_soname.rs:165-207`): the intended redirect for bare and path spellings, prefix-only behaviour, duplicate-separator and non-UTF-8 prefixes, and pass-through for every named near miss, the empty name, `/` and the trailing-slash forms. Declared `#[cfg(test)]` with no `#[ignore]`, no real library and no loader call. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `driver_alias_preserves_the_directory_prefix_and_other_bytes` (`src/cuda_soname.rs:211-217`): the rewrite is the preserved prefix plus `libcuda.so.1`, exactly two bytes longer, nothing else touched. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `interposer_forwards_the_alias_first_then_the_original_name` (`src/cuda_soname.rs:224-252`): runs the real `interposed_open` against recording loaders and asserts alias-first with the caller's flags, original retried on alias failure, near miss forwarded once, null forwarded. The loader is a control-flow double only (D-REV-2). Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `anchor_call_sites_remain_at_the_cuda_entry_points` (`src/cuda_soname.rs:257-265`): `include_str!("cuda.rs")` asserts both entry points still reference `cuda_soname::anchor()`, so deleting one fails a test. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [ ] Add `exactly_one_symbol_is_interposed` (`src/cuda_soname.rs:270-278`): `include_str!("cuda_soname.rs")` asserts exactly one `#[unsafe(no_mangle)]` export and no `export_name`, closing the audit finding that "no other symbol SHALL be interposed" had no failing test. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).

## Addendum and gap record

- [x] Record addendum #4 in `openspec/changes/driver-offline-preflight` pointing the GAP-DRV-09 passages at this package and the code. Recorded on this pass. Evidence: inspected (structure); proof NOT_RUN(builds paused: page-cache investigation).
- [x] Append the dated GAP-DRV-09 status line in `docs/review-2026/gaps.md` without renumbering or rewriting other gaps, and qualify the pre-exit Observed-impact sentence. Recorded on this pass. Evidence: inspected (structure); proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add the `cuda-loader-interposer-bound` row to `openspec/SHA-PROVENANCE.md` as `new-this-wave` with the base it was cut from and update the summary counts; the post-commit audit sets the authored-at SHA once the package lands. Recorded on this pass. Evidence: inspected (structure).

## Ledger rebuild

- [x] Rebuild the proof ledger (`python3 .devgate/scripts/openspec_proof_gate.py --root . --build`) after the openspec content changes. Rebuilt on this pass (Python, not a Rust build). The new requirement `drv-sel-07` is bound by the `// spec: drv-sel-07` marker in `src/cuda_soname.rs`; the bound digest is of code and tests that have not been compiled, so proving the binding is not a passing test. Evidence: inspected; the post-commit audit re-runs it.

## Validation

- [ ] `cargo test --locked --features cuda` for the four `cuda_soname::tests`. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).
- [ ] `cargo clippy --locked --features cuda` clean. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).

## Notes

The post-commit independent audit owns every tick; the author checks nothing.
No device, driver or transfer runs in this change: the tests exercise the pure
decision helper, the forward against a recording loader function pointer, and
the anchor call sites, and every real-library or device result stays
`NOT_RUN`.

## Audit note (2026-12-25)

The post-commit independent audit ticked the eleven code-and-record rows on the
inspected evidence the adjudication accepted: the `# Bound` module doc, the
alias-table removal with the two-line pointer at `src/cuda.rs:420-421`, the
`interposed_open`/`dlopen` split, the four `cuda_soname` tests (decision table,
prefix preservation, forwarded-alias-first, anchor call sites), addendum #4 in
`driver-offline-preflight`, the dated GAP-DRV-09 status line in
`docs/review-2026/gaps.md`, the `SHA-PROVENANCE.md` row, and the proof-ledger
rebuild (27/59, re-run with the gate). The two cargo rows stay unchecked as
`NOT_RUN(builds paused: page-cache investigation)` -- no measured evidence
exists, so no cargo row is closed. GAP-DRV-09 in `docs/review-2026/gaps.md`
carries no checkbox to tick (the Status line's "box" is prose); it was left as
written.
