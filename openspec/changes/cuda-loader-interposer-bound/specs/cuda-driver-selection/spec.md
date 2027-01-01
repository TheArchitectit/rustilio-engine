
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: The global loader interposition is bounded to one exact name
<!-- id: drv-sel-07 -->

The process SHALL interpose the caller's `dlopen` only so that a byte-exact, unversioned final path component `libcuda.so` is rewritten to the versioned driver soname `libcuda.so.1`, path-preserving. The rewrite SHALL copy every byte before the final component untouched. The bound SHALL be enumerated by an always-run test that shows only the intended name changes and passes near misses through.

#### Scenario: Normal — the one intended redirect

- **WHEN** an in-process caller opens the byte-exact unversioned final component `libcuda.so`, with or without a directory prefix
- **THEN** only that final component is rewritten to `libcuda.so.1` and every byte before it is preserved

#### Scenario: Bound is enumerated

- **WHEN** the always-run test module runs with no device, driver or real library
- **THEN** it asserts the intended redirect and every named near miss against the real decision rule and confirms only the intended name changes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-07 | DONE | `src/cuda_soname.rs` | `src/cuda_soname_tests.rs` |


### Requirement: Every other loader name forwards unchanged
<!-- id: cuda-loader-interposer-bound-01 -->

Every other name -- any other final component, a versioned or suffixed spelling, an empty name, or a name whose final component is empty because of a trailing separator -- SHALL forward unchanged, with the caller's `flags` and a null filename forwarded unchanged.

#### Scenario: Normal — everything else forwards unchanged

- **WHEN** a caller opens `libcuda.so.1`, a suffixed near miss, a different library, an empty name or a trailing-slash spelling
- **THEN** the original name and `flags` are forwarded to the system loader unchanged

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| cuda-loader-interposer-bound-01 | PARTIAL | `src/cuda_soname.rs` | `crates/rustilio-cuda/src/cuda_soname_tests.rs` - crates/rustilio-cuda/src/cuda_soname_tests.rs is the verification: `interposer_forwards_the_alias_first_then_the_original_name` and `interposer_forwards_unchanged_when_the_alias_exceeds_the_stack_bound` load the real interposer and assert every other loader name forwards unchanged. Open item: that file does not carry this requirement id and it is owned by the lane that adds source markers, so the binding is uncited rather than claimed. |

### Requirement: A failed alias open retries the original name and interposes no other symbol
<!-- id: cuda-loader-interposer-bound-02 -->

If the alias open fails, the original name SHALL be retried unchanged, and no other symbol SHALL be interposed.

#### Scenario: Failure — the alias open fails

- **WHEN** the rewritten `libcuda.so.1` open fails
- **THEN** the original name is retried unchanged so the forward stays faithful for every input

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| cuda-loader-interposer-bound-02 | PARTIAL | `src/cuda_soname.rs` | `crates/rustilio-cuda/src/cuda_soname_tests.rs` - crates/rustilio-cuda/src/cuda_soname_tests.rs is the verification: `interposer_forwards_the_alias_first_then_the_original_name` asserts a failed alias open retries the original name and that no other symbol is interposed. Open item: that file does not carry this requirement id and it is owned by the lane that adds source markers, so the binding is uncited rather than claimed. |
