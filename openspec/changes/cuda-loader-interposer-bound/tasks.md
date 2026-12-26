# Tasks

This package implements and re-documents the bounded loader
interposition in this wave; the post-commit independent audit owns every tick.
Fourteen boxes are checked, all written by the independent audits: the twelve
code-and-record rows (2026-12-25 wave, incl. `exactly_one_symbol_is_interposed`)
and the two validation rows in the 2026-12-26 tick write. The cargo-evidence
pause is over as of 2026-12-26 (measured cell:
`docs/qa/2026-12-26-g0-cargo-cell.md`), so the two validation rows carry
measured dispositions. No box remains unchecked in this file; any future row
follows the same rule — only the independent audit writes ticks.

## Bound the interposition

- [x] Add the `# Bound` module-doc section stating the limits read from the code: only the byte-exact final path component `libcuda.so` redirects; the rewrite is path-preserving to `libcuda.so.1`; the original name is retried on an alias-open failure; `flags` and a null filename are forwarded; no other symbol is interposed; the anchor requirement stands with a source test pinning its call sites. Implemented on code at `src/cuda_soname.rs:19-51` (the `# Bound` module-doc section; measured `13-41` at the authoring commit, re-anchored after the 2026-12-26 rewrites); statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Remove the duplicated alias table from `src/cuda.rs` and leave a two-line pointer comment at the owning test module (`src/cuda.rs:420-421`). Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Split the interposer so the forward is testable: `interposed_open` (`src/cuda_soname.rs:146-164`) takes the real loader as a function pointer; the exported `dlopen` (`:135-141`, `#[unsafe(no_mangle)]` at `:135`) only resolves it and delegates. Behaviour unchanged. (Measured at the authoring commit as `:98-116` / `:87-93`; re-anchored after the 2026-12-26 rewrites.) Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).

## Enumerate the bound with an always-run test

- [x] Add `driver_alias_decision_table_covers_exact_name_and_near_misses` (`src/cuda_soname_tests.rs:45-87`): the intended redirect for bare and path spellings, prefix-only behaviour, duplicate-separator and non-UTF-8 prefixes, and pass-through for every named near miss, the empty name, `/` and the trailing-slash forms. Declared `#[cfg(test)]` with no `#[ignore]`, no real library and no loader call. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `driver_alias_preserves_the_directory_prefix_and_other_bytes` (`src/cuda_soname_tests.rs:91-97`): the rewrite is the preserved prefix plus `libcuda.so.1`, exactly two bytes longer, nothing else touched. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `interposer_forwards_the_alias_first_then_the_original_name` (`src/cuda_soname_tests.rs:104-132`): runs the real `interposed_open` against recording loaders and asserts alias-first with the caller's flags, original retried on alias failure, near miss forwarded once, null forwarded. The loader is a control-flow double only (D-REV-2). Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `anchor_call_sites_remain_at_the_cuda_entry_points` (`src/cuda_soname_tests.rs:137-145`): `include_str!("cuda.rs")` asserts both entry points still reference `cuda_soname::anchor()`, so deleting one fails a test. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add `exactly_one_symbol_is_interposed` (`src/cuda_soname_tests.rs:154-179`): `include_str!("cuda_soname.rs")` asserts exactly one `#[unsafe(no_mangle)]` export and no renamed export in either the pre-2024 bare or the edition-2024 `#[unsafe(...)]` spelling, counting only lines whose first tokens are the attribute and assembling each needle with `concat!` so the module's own prose and assertions are not evidence for themselves; it closes the audit finding that "no other symbol SHALL be interposed" had no failing test. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo proof NOT_RUN(builds paused: page-cache investigation).

## Addendum and gap record

- [x] Record addendum #4 in `openspec/changes/driver-offline-preflight` pointing the GAP-DRV-09 passages at this package and the code. Recorded on this pass. Evidence: inspected (structure); proof NOT_RUN(builds paused: page-cache investigation).
- [x] Append the dated GAP-DRV-09 status line in `docs/review-2026/gaps.md` without renumbering or rewriting other gaps, and qualify the pre-exit Observed-impact sentence. Recorded on this pass. Evidence: inspected (structure); proof NOT_RUN(builds paused: page-cache investigation).
- [x] Add the `cuda-loader-interposer-bound` row to `openspec/SHA-PROVENANCE.md` as `new-this-wave` with the base it was cut from and update the summary counts; the post-commit audit sets the authored-at SHA once the package lands. Recorded on this pass. Evidence: inspected (structure).

## Ledger rebuild

- [x] Rebuild the proof ledger (`python3 .devgate/scripts/openspec_proof_gate.py --root . --build`) after the openspec content changes. Rebuilt on this pass (Python, not a Rust build). The new requirement `drv-sel-07` is bound by the `// spec: drv-sel-07` marker in `src/cuda_soname.rs`; the bound digest is of code and tests that have not been compiled, so proving the binding is not a passing test. Evidence: inspected; the post-commit audit re-runs it.

## Validation

- [x] `cargo test --locked --features cuda` for the nine `cuda_soname` tests. Evidence: measured 2026-12-26 -- the lib target runs 17/17, and the recorder tests passed a 40-run parallel stress 40/40 after the race fix below (`docs/qa/2026-12-26-g0-cargo-cell.md`).
- [x] `cargo clippy --locked --features cuda` clean. Evidence: measured 2026-12-26 -- clean, and the CI-shaped `--all-targets -- -D warnings` form is clean as well.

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
`interposed_open`/`dlopen` split, the four `cuda_soname` tests it closed
(decision table, prefix preservation, forwarded-alias-first, anchor call
sites) — the `exactly_one_symbol_is_interposed` row was ticked separately by
the post-fix audit note below, making twelve code-and-record rows in the
2026-12-25 wave in total —
addendum #4 in
`driver-offline-preflight`, the dated GAP-DRV-09 status line in
`docs/review-2026/gaps.md`, the `SHA-PROVENANCE.md` row, and the proof-ledger
rebuild (27/59, re-run with the gate). The two cargo rows stay unchecked as
`NOT_RUN(builds paused: page-cache investigation)` -- no measured evidence
exists, so no cargo row is closed. GAP-DRV-09 in `docs/review-2026/gaps.md`
carries no checkbox to tick (the Status line's "box" is prose); it was left as
written.
- 2026-12-25 (alpha.5 wave): the `exactly_one_symbol_is_interposed` row stays unchecked -- the test at `src/cuda_soname.rs:270-278` is unsatisfiable as written because `include_str!("cuda_soname.rs")` also reads its own doc comment and assertion strings, so the `#[unsafe(no_mangle)]` count is 3 (the attribute at `:86` plus the doc mention at `:34` and the literal at `:273`) and `contains("export_name")` is true (the doc at `:268` and the message at `:277`); no tick until the source read is narrowed to the export lines. Superseded by the two notes below. Evidence: measured (source-text count); cargo NOT_RUN(builds paused).
- 2026-12-25 (alpha.5 corrections): the previous note's blocker is closed on code. `exactly_one_symbol_is_interposed` now scans `include_str!("cuda_soname.rs")` by line, counting only lines whose leading tokens are the attribute, and builds both needles with `concat!`, so the self-read is gone: the source-pinned count is 1 for the `no_mangle` export (`:86`) and 0 for a renamed export. Statically mirrored over the file text (count 1 / 0); cargo proof still NOT_RUN(builds paused), so no tick was written here -- the post-commit audit owns the row.
- 2026-12-25 (post-fix audit): independent post-commit audit ticked `exactly_one_symbol_is_interposed` at HEAD `cce13f5` (fix `a5b8f38`, parent). Static mirror over `src/cuda_soname.rs` (295 lines): the `#[test]` fn spans `:274-294` with no `#[ignore]`, the module holds exactly 5 `#[test]` fns, and replicating the test's scan (`lines()` -> `trim_start` -> `starts_with` on the `concat!` needles) yields `#[unsafe(no_mangle)]` = 1 (line 86, the exported `dlopen`; the `//!` doc at `:34` and the `let` literal at `:276` do not start with the attribute) and `#[export_name` = 0, so both assertions (1 and 0) hold and the test is the failing test for a second `no_mangle` export the row claims. The tick was added for this row only; cargo proof remains NOT_RUN(builds paused). Evidence: measured (source-text scan); cargo NOT_RUN(builds paused).
- 2026-12-25 (post-commit audit of fd1fca9): the five interposer tests moved to `src/cuda_soname_tests.rs` (declared `#[cfg(test)] #[path]` at `src/cuda_soname.rs:125-127`), the edition-2024 `#[unsafe(export_name)]` needle added, and GAP-DOC-02 re-derived; no row was ticked or unticked (`exactly_one_symbol_is_interposed` stays ticked on the prior evidence, which the move and the widened needle do not void). Gates: gen-checksums verify PASS (77 checksums); proof gate honest state (build 27/59, check 33 expected failures = 32 unproven + `__gap-manifest__`); spec-index PASS; version-truth PASS; regression_check PASS over `fd1fca9^..fd1fca9` (0 over hard limit); check-release PASS at pristine `fd1fca9` (the audit worktree is dirty by design with the rebuilt ledger plus pre-existing doc edits); D-REV-1 deny sweep CLEAN over all 255 added lines. Prose-only falsities in the commit's own re-derivations were corrected in place: the declaration citations now read `src/cuda_soname.rs:125-127` (design/proposal/traceability), the "126 lines" figures now read 127 (design.md and this package's driver-offline-preflight addendum), the retry citation now reads `:115` (design and traceability), the un-narrowed-count claim now reads 2 not 3, the None-arm citation now reads `:51`, and the re-derivation's recompile citation now reads `src/cuda.rs:113-116`. Evidence: measured (source-text within git); cargo NOT_RUN(builds paused).
- 2026-12-25 (post-commit audit of cb3fcae/d9d1c95): docs-only wave (GAP-DOC-01 and GAP-DOC-03 exits, the fd1fca9 audit prose corrections, and the alpha.6 README note; annotated tag `v0.1.0-alpha.6` -> `d9d1c95074581678daee1ed767a4c76878703553`); no row was ticked or unticked. Verified the corrections against HEAD source: declaration at `src/cuda_soname.rs:125-127` with the file at 127 lines, un-narrowed `#[unsafe(no_mangle)]` count 2, None arm `:51`, retry `:115`, recompile `src/cuda.rs:113-116`, `compute_*` at `src/cuda.rs:61,105`, and PACK_SIZE/PACK_SHA at `src/local_chat_api.rs:907-908`. Prose-only falsities corrected in place: GAP-DOC-03 status now cites `src/local_chat_api.rs:907-908`, its Location now reads `docs/qwen36-gguf.md:10`, GAP-DOC-01 Location names the live gates (`02:60-61`, `05:25-28`, `04:31,178,918`), GAP-DOC-02 Location points at the re-derivation (`02:7,23`), and `03-engine-integration-design.md:170` now cites `src/cuda.rs:61,105`; the commit message's DRV-03 status-line claim is inaccurate (no DRV-03 status line exists) but is not amendable in this read-only audit. Gates: proof-gate build 27/59 (32 unproven) with the expected 33-failure check, spec-index PASS (716), check-release PASS count=0 limit=5 latest=v0.1.0-alpha.6 head=d9d1c95 (run on pristine HEAD content, then the prose edits re-applied). Evidence: measured (source-text within git and gate output); cargo NOT_RUN(builds paused).

### Addendum #5 (2026-12-26) — the recorder tests raced; fix and regression row

First execution of the whole `cuda_soname` test module found a defect this
package's records could not have seen while builds were paused: the three
loader-recording tests (`interposer_forwards_the_alias_first_then_the_original_name`,
`interposer_preserves_the_directory_prefix_and_non_utf8_bytes`,
`interposer_forwards_unchanged_when_the_alias_exceeds_the_stack_bound`) share
the process-global `CALLS` recorder while the harness runs tests on parallel
threads. The first parallel run failed 2 of 17 with the other test's fixture
inside `take_calls()`; a 40-run stress measured 13 failures. Fix `fc5c09d`:
each test holds `isolated()` (a static serial mutex) for its whole body and the
acquisition drains residue, so a panic in one test cannot pollute the next;
post-fix the same stress is 0/40 and the full matrix is 77 passed / 0 failed /
2 ignored. The same commit retires the `1 as *mut c_void` doubles in favour of
`std::ptr::dangling_mut::<c_void>()`, because the CI-shaped
`-D warnings` clippy form failed 5 times on `manual_dangling_ptr`. The defect is
registered as `FAIL-SONAME-TEST-RACE` in `.guardrails/failure-registry.jsonl`
with the named regression test
`PreventionRegressionTests.test_interposer_recorder_is_test_isolated`. Measured
cell: `docs/qa/2026-12-26-g0-cargo-cell.md`. Test line numbers cited earlier in
this file predate the fix and the tree-wide rustfmt commit `0de3b73`; source
ranges too — the three re-anchored ranges above carry both spellings; any other
cited range predates the 2026-12-26 rewrites. The
proof-ledger rebuild in the record commit re-binds the changed sources. No row
is ticked here.

### Tick write (2026-12-26)

The independent post-commit audit cycle over `7140fab..ba670b8` (audits of
`fc5c09d`/`0de3b73`/`7140fab`, `34cd629`, `3adfad2`, `f5f50f3`, `adcb428`,
`ba670b8`) justified the two validation-row ticks above on the measured cell
`docs/qa/2026-12-26-g0-cargo-cell.md` (matrix 77 passed / 0 failed / 2 ignored;
clippy both forms clean; fmt clean; the post-split re-measure at `34cd629` and
its corrections). No implementation row in this package was ticked.
