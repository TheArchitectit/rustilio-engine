## ADDED Requirements

### Requirement: Bounded GGUF index inspection
<!-- id: qwen36-gguf-foundation-01 -->

The engine SHALL inspect a local little-endian GGUF v3 index within declared header and count limits and reject truncated, unknown or overlapping tensor descriptors in this supported subset.

#### Scenario: Valid target manifest
- **WHEN** the pinned Qwen3.6-35B-A3B-UD-Q4_K_XL index is read
- **THEN** its metadata, quantization tags, tensor shapes, absolute offsets and byte extents agree with the independent GGUF reader

#### Scenario: Invalid tensor span
- **WHEN** a descriptor overflows, is misaligned or conflicts with another tensor span
- **THEN** inspection fails before any tensor payload is read

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-gguf-foundation-01 | PARTIAL | `src/gguf.rs` | `tests/gguf.rs` `real_qwen36_all_descriptors_and_quant_rows_match_independent_oracle` (metadata, tags, shapes, offsets and extents against the independent reader) and `bounded_index_checks_tensor_alignment_extents_and_types` (overflow, misalignment and span conflict refused before payload) - both opt-in real-range/CPU cases, NOT_RUN in CI |

### Requirement: Checked common-backend projection
<!-- id: qwen36-gguf-foundation-02 -->

The engine SHALL dequantize only bounded rows of supported tensor types and prepare an FP32 projection with the existing backend contract.

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Scenario: Mixed-precision rows agree with reference
- **WHEN** verified rows from the actual published model are decoded and projected
- **THEN** the decoded values and CPU outputs match independent GGUF and numerical references within the tracked table's approved bounds

#### Scenario: Requested rows exceed a tensor or exceed the read budget
- **WHEN** the span is outside the known checked layout or decode limit
- **THEN** no fallback tensor or unbounded allocation is used

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-gguf-foundation-02 | PARTIAL | `src/qwen36.rs`, `src/gguf.rs` | `tests/gguf.rs` `real_qwen36_all_descriptors_and_quant_rows_match_independent_oracle` and `row_limits_check_ranges_before_reading_and_reject_nonfinite` (no fallback tensor and no unbounded allocation past the decode limit) - opt-in real-range case, NOT_RUN in CI |

### Requirement: Exact routed and shared FFN behavior
<!-- id: qwen36-gguf-foundation-03 -->

The Qwen3.6 feed-forward slice SHALL compute a top-k normalized route, selected expert SwiGLU products and the sigmoid-gated shared expert using the same projection contract and a caller-supplied checked hidden state.

#### Scenario: Actual block-0 output matches independent calculation
- **WHEN** a fixed hidden vector is evaluated using the verified genuine Qwen3.6 tensor ranges
- **THEN** expert IDs match exactly and router logits, gate weights and the combined vector satisfy the tracked table's approved tolerances

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Scenario: Selected ranges are unavailable
- **WHEN** verification would read an unfetched span in the range-backed test corpus
- **THEN** the test fails rather than using the carrier's sparse zeroes as weights

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-gguf-foundation-03 | PARTIAL | `src/qwen36.rs` | `tests/gguf.rs` `real_qwen36_complete_first_block_matches_independent_oracle` asserts the top-k expert ids, the route parity and the shared-plus-routed FFN vector, and refuses a denied expert read - opt-in real-range case, NOT_RUN in CI |

### Requirement: Tracked numerical tolerances
<!-- id: qwen36-gguf-foundation-04 -->

Every numerical match against an oracle in the Qwen3.6 packages SHALL cite the tracked tolerance table at `openspec/changes/qwen36-gguf-foundation/tolerances.md` by revision. A gate without an approved value in that table SHALL be reported NOT_RUN with `BLOCKED: architect input (see evidence-governance-addenda)` rather than pass on an embedded, observed or test-local threshold.

#### Scenario: An unapproved numeric gate stays open
- **WHEN** a numerical requirement's gate is absent from the current table revision
- **THEN** the gate is recorded NOT_RUN and no test constant or measured error is treated as its tolerance

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-gguf-foundation-04 | RECORD | `openspec/changes/qwen36-gguf-foundation/tolerances.md` | `openspec/changes/qwen36-gguf-foundation/tolerances.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It requires every numerical match to cite the table by path and revision and records an unapproved gate as NOT_RUN with BLOCKED: architect input. Revision 2026-12-25a carries no approved value, so every numeric gate in the package stays BLOCKED and the row stays RECORD. |
