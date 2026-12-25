# Traceability

The requirement of this delta is `drv-sel-07` (added, the global loader
interposition bounded to the exact unversioned `libcuda.so`) in
[`specs/cuda-driver-selection/spec.md`](specs/cuda-driver-selection/spec.md),
placed under the owning `cuda-driver-selection` capability so no id exists in
two capability directories. This package adds the new id and modifies none.
Every row in [`tasks.md`](tasks.md) is unchecked and no requirement is
verified. The disposition column is the current state; the evidence class is the
class the row would need to close, and no row is closed by plan text.

| Requirement | Task rows | Evidence class needed | Disposition |
| --- | --- | --- | --- |
| drv-sel-07 only the exact unversioned `libcuda.so` redirects | decision-table test; `driver_soname_alias` reads the final component byte-exact | measured (`cargo test --locked --features cuda`) | open |
| drv-sel-07 the rewrite is path-preserving | prefix-preservation test | measured (`cargo test --locked --features cuda`) | open |
| drv-sel-07 everything else forwards unchanged, flags and null included | decision-table near misses; `interposer_forwards_the_alias_first_then_the_original_name` (recording loader) | measured (`cargo test --locked --features cuda`) | open |
| drv-sel-07 a failed alias open retries the original name | forward test, failing loader | measured (`cargo test --locked --features cuda`) | open |
| drv-sel-07 no other symbol is interposed | `exactly_one_symbol_is_interposed` (source: one `#[unsafe(no_mangle)]`, no `export_name`) | measured (`cargo test --locked --features cuda`) | open |
| drv-sel-07 the anchor keeps the interposer linked | `anchor_call_sites_remain_at_the_cuda_entry_points` (source assertion) | measured (`cargo test --locked --features cuda`) | open |

The exit is implemented on code at this commit, but no disposition changes: a
row closes only on its measured evidence, and builds-paused leaves every
cargo-driven proof `NOT_RUN`.

## Source map

- **Marker:** `// spec: drv-sel-07` (`src/cuda_soname.rs:1`), the proof gate's
  binding of this requirement to the implementing file.
- **Decision rule:** `driver_soname_alias` (`src/cuda_soname.rs:48-60`) splits at
  the last `/` (`:48-51`), matches the final component byte-exact against
  `b"libcuda.so"` (`:52-54`), and rewrites only it to `libcuda.so.1` with the
  prefix copied (`:55-58`).
- **Interposer:** `dlopen` (`src/cuda_soname.rs:87-93`) resolves the real loader
  via `dlsym(RTLD_NEXT, "dlopen")` (`real_dlopen`, `:69-79`) and calls
  `interposed_open` (`:98-116`), which forwards a null filename (`:98-100`),
  opens the alias first (`:105-112`), and retries the original name on failure
  (`:112-114`).
- **Anchor:** `anchor` (`src/cuda_soname.rs:121-123`); call sites
  `src/cuda.rs:32` and `:82`.
- **Docs:** `# Bound` module section (`src/cuda_soname.rs:13-41`); the
  duplicated table in `src/cuda.rs` is now the two-line pointer comment
  (`src/cuda.rs:420-421`).
- **Tests:** `src/cuda_soname_tests.rs` (declared `#[cfg(test)] #[path]` at
  `src/cuda_soname.rs:124-126`) --
  `driver_alias_decision_table_covers_exact_name_and_near_misses` (`src/cuda_soname_tests.rs:45-87`),
  `driver_alias_preserves_the_directory_prefix_and_other_bytes` (`src/cuda_soname_tests.rs:91-97`),
  `interposer_forwards_the_alias_first_then_the_original_name` (`src/cuda_soname_tests.rs:104-132`),
  `anchor_call_sites_remain_at_the_cuda_entry_points` (`src/cuda_soname_tests.rs:137-145`),
  `exactly_one_symbol_is_interposed` (`src/cuda_soname_tests.rs:154-179`).

## Named gaps

- **builds-paused.** Heavy Rust builds are paused on this host (page-cache
  investigation). The five tests and every cargo row are
  `NOT_RUN(builds paused)`; they stay open and are never closed by the code
  existing.
- **forward-double.** The forward test's loader is a recording double. It proves
  the control flow (alias first, original retried, direct forward, null) and
  makes no library-load, parity or device claim (D-REV-2).
- **anchor-source-test.** The anchor test asserts the two production call sites
  exist in `src/cuda.rs`; it cannot observe the linker dropping the object in a
  binary that was never built. Builds-paused leaves that half unverified.
- **interposition-not-proven-non-exploitable.** The bound states that exactly
  one name redirects and the forward is faithful; it does not claim global symbol
  interposition is safe. That is the recorded gap GAP-DRV-09's exit, not a proof
  of non-exploitability.
- **not-a-tick.** This package records the GAP-DRV-09 exit on code. The checkbox
  in `docs/review-2026/gaps.md` and every task box stay with the post-commit
  audit.

## The bound is exactly one name

The intended redirect is the byte-exact unversioned final component
`libcuda.so`; everything the decision table names as a near miss forwards
unchanged. The rewrite is path-preserving and two bytes longer, and a failed
alias open retries the original name, so the forward is faithful for every
input. The exposure is bounded and documented, and the enumeration test states
that bound against the real rule.
