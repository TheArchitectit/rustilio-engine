# packed-operators (P4.1, proposed)

## ADDED Requirements

### Requirement: Packed tensors are addressed by checked physical ranges
<!-- id: product-efficiency-01 -->

The engine SHALL address every packed tensor through an immutable descriptor declaring quant/dtype, block size, shape, byte offset, byte length and alignment, and SHALL validate range, overlap, alignment and hash against the inspected file before the tensor is read.

#### Scenario: Complete descriptor set
- **WHEN** descriptors cover the inspected file with no overlap and every range and alignment check passes
- **THEN** the engine admits the descriptor set as the immutable model identity for that run

#### Scenario: Truncated or overlapping range
- **WHEN** a descriptor points outside the file, overlaps another tensor, or fails its declared alignment
- **THEN** ingest fails before any tensor read and names the descriptor, range and failed check

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-01 | RECORD | `src/artifact/gguf/packed.rs`, `tests/packed_descriptors.rs` | `tests/packed_descriptors.rs` `bad_ranges_and_partial_rows_fail_without_reading_payload`, `require_measured_pin_and_recheck_held_file_before_io`, `stable_complete_set_owns_its_layout_across_requests_and_two_loads` and `independent_index_agrees_on_each_physical_range_and_type`; the real-pack and laptop results are NOT_RUN |

### Requirement: Each packed operator matches its declared quantization
<!-- id: product-efficiency-02 -->

An operator SHALL decode only the quant family and block layout its capability declares, SHALL match an independent CPU oracle within the declared tolerance on pinned ranges before graph use, and SHALL refuse a tensor whose bytes cannot produce the declared layout.

#### Scenario: Heterogeneous per-tensor quants
- **WHEN** one model declares different quant types per tensor
- **THEN** each tensor dispatches to a capability whose family and block layout match, and decoded values do not depend on other tensors' types

#### Scenario: Label and bytes disagree
- **WHEN** a tensor's label names a quant type its inspected block layout cannot produce
- **THEN** the operator returns a capability error and does not reinterpret or silently convert the bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-02 | RECORD | `src/artifact/gguf/packed.rs`, `tests/packed_operators.rs` | `tests/packed_operators.rs` `q6k_rows_match_independent_ggml_output_bits_exactly` and `mixed_f32_and_q6k_calls_keep_dispatch_and_caller_storage_independent`; Q4_K rows are refused by design and the real-model run is NOT_RUN |

### Requirement: Operator scratch is bounded and declared
<!-- id: product-efficiency-03 -->

Every packed operator SHALL declare its maximum scratch bytes for a given shape, and the engine SHALL allocate within that declaration and the supplied tier budget, failing before allocation or weight read when either is exceeded.

#### Scenario: Scratch within budget
- **WHEN** a call's declared scratch fits the supplied budget
- **THEN** the call allocates no more than the declared bound and releases it at the end of the call

#### Scenario: Scratch exceeds budget
- **WHEN** a shape requires more scratch than the declared bound or the tier budget allows
- **THEN** the call fails before allocating or reading weights and reports requested and available bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-03 | RECORD | `src/artifact/gguf/packed.rs`, `tests/packed_operators.rs` | `tests/packed_operators.rs` `capability_table_is_per_family_and_declares_fixed_scratch` and `unsupported_family_and_every_bad_budget_or_shape_fail_before_weight_reads` |
