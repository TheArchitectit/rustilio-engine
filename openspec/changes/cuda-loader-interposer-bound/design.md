# Design

This package records the `GAP-DRV-09` exit on code: the global `dlopen`
interposition is bounded to the exact unversioned `libcuda.so` spelling, the
bound is enumerated by an always-run test, and the forward itself is exercised
through the real interposer with the loader passed in. It adds one requirement,
`drv-sel-07`, in the owning `cuda-driver-selection` capability and ticks no box.

## The rule, read from the code

`driver_soname_alias` (`src/cuda_soname.rs:48-60`) is the whole decision
surface. It splits the requested bytes at the last `/` into `(dir, name)`
(`rposition`, `:48-51`; no separator means the whole input is the name, `:51`),
and rewrites only when `name == b"libcuda.so"` byte-exact (`:52-54`). The
rewrite copies `dir` unchanged and appends `b"libcuda.so.1"` (`:55-58`), so it
is path-preserving and exactly two bytes longer.

Consequences the bound states, all derived from that split, not asserted beside
it:

- only the final component decides: `libcuda.so.bak/libcuda.so` aliases while
  `libcuda.so.1/libcuda.so.bak` does not;
- a trailing `/` leaves the final component empty, so `libcuda.so/` and
  `libcuda.so//` forward;
- duplicate separators and non-UTF-8 bytes in the prefix are copied untouched.

## The interposer

The interposer is split so the forward is testable without a loader.
`interposed_open` (`src/cuda_soname.rs:98-116`) takes the real loader as a
function pointer and holds the whole decision: a null filename forwards
unchanged (`:98-100`); a matched alias is opened first (`:105-112`); when it
succeeds the handle is returned, and when it fails (or the `CString` build
fails) the original name is retried unchanged (`:115`). The exported
`dlopen` (`:87-93`) only resolves the real loader once via
`dlsym(RTLD_NEXT, "dlopen")` (`real_dlopen`, `:69-79`) and calls
`interposed_open`; it is the only `#[unsafe(no_mangle)]` item, and `dlsym` is
used internally, so no other symbol is interposed. `anchor` (`:121-123`) takes
the address of the interposed `dlopen` so the linker keeps the object; the two
call sites are `src/cuda.rs:32` and `:82`.

## The enumeration tests

`tests` (`src/cuda_soname_tests.rs`, declared at `src/cuda_soname.rs:125-127`)
is `#[cfg(test)]`, always run, no
`#[ignore]`, no real library and no device. The loader function pointer is the
only double, and it stands in for control flow only (D-REV-2):

- `driver_alias_decision_table_covers_exact_name_and_near_misses`
  (`src/cuda_soname_tests.rs:45-87`) drives a `TABLE` of `(requested, expected)` through the real
  helper. It carries the intended change for the bare and path spellings
  (`libcuda.so`, `/libcuda.so`, `/x/libcuda.so`, a toolkit `lib64` path),
  prefix-only behaviour (`libcuda.so.bak/libcuda.so`), duplicate separators
  (`//libcuda.so`, `dir//libcuda.so`), a non-UTF-8 prefix (`/x/\xff/libcuda.so`),
  and pass-through for the empty name, `/`, the trailing-slash forms
  (`libcuda.so/`, `libcuda.so//`), the versioned and suffixed spellings
  (`libcuda.so.1`, `.12`, `.stub`, `.bak`), `libcuda.so64`, `xlibcuda.so`,
  `libcudart.so`, `libnvrtc.so.12`, `libnvidia-ml.so.1`, `libc.so.6`, and the
  prefix-only non-matches.
- `driver_alias_preserves_the_directory_prefix_and_other_bytes` (`src/cuda_soname_tests.rs:91-97`)
  asserts the result is the preserved prefix plus `libcuda.so.1`, exactly two
  bytes longer.
- `interposer_forwards_the_alias_first_then_the_original_name` (`src/cuda_soname_tests.rs:104-132`)
  runs the real `interposed_open` against recording loaders and asserts the four
  forward clauses: a match opens `libcuda.so.1` once with the caller's exact
  flags and returns that handle; a rejected alias retries the original name with
  the same flags; a near miss is forwarded directly, once; a null filename is
  forwarded. This is the forward path the decision table cannot reach.
- `anchor_call_sites_remain_at_the_cuda_entry_points` (`src/cuda_soname_tests.rs:137-145`) reads
  `src/cuda.rs` with `include_str!` and asserts both entry points still call
  `cuda_soname::anchor()`, so deleting either reference fails a test rather than
  silently un-linking the interposition.
- `exactly_one_symbol_is_interposed` (`src/cuda_soname_tests.rs:154-179`) reads this module's source
  and asserts exactly one `#[unsafe(no_mangle)]` export and no renamed export
  in either the pre-2024 bare or the edition-2024 `#[unsafe(...)]` spelling, so
  a second interposed symbol fails a test instead of widening the bound. The
  count is taken over lines whose first tokens are the attribute, and each
  needle is assembled with `concat!`, so this module's own prose and assertion
  strings are excluded -- an un-narrowed substring count reads 2, not 1.

## Documentation

The `# Bound` module-doc section (`src/cuda_soname.rs:13-41`) states the same
limits and cites `docs/review-2026/gaps.md` GAP-DRV-09. The duplicated alias
table that had lived in `src/cuda.rs` was removed and replaced by a two-line
pointer comment (`src/cuda.rs:420-421`) at the test module that now owns it, so
`src/cuda.rs` shrank. The tests themselves live in `src/cuda_soname_tests.rs`
(declared `#[cfg(test)] #[path]` at `src/cuda_soname.rs:125-127`): the
source-text assertions read the module they bound, never their own text, and
`src/cuda_soname.rs` is 127 lines after the fifth test moved to `src/cuda_soname_tests.rs`.

## Evidence

Static review only. Heavy Rust builds are paused on this host (page-cache
investigation), so no `cargo test` or build ran and every validation row is
`NOT_RUN(builds paused)`. The exit is implemented on code at this commit; the
proof rows stay open until builds resume, and the post-commit audit owns every
tick.
