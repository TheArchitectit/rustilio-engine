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
| product-efficiency-01 | RECORD | `src/artifact/gguf/packed.rs`; `tests/packed_descriptors.rs` | Synthetic single-file evidence: [PT-0009](../../evidence/p41a.md) and [independent review](../../reviews/p41a-packed-descriptors.md). Real-pack execution and laptop results remain NOT_RUN; this row is not independent acceptance or a device qualification. |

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
| product-efficiency-02 | RECORD | `src/artifact/gguf/packed.rs`; `tests/packed_operators.rs` | Synthetic CPU evidence: [PT-0010](../../evidence/p41b.md). Exact independent GGML bits cover three pinned Q6_K rows and mixed F32/Q6_K dispatch; Q4_K is rejected. Real-model, laptop and device execution remain NOT_RUN; this row is not independent acceptance. |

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
| product-efficiency-03 | RECORD | `src/artifact/gguf/packed.rs`; `tests/packed_operators.rs` | Synthetic CPU evidence: [PT-0010](../../evidence/p41b.md). F32/Q6_K declare 0/64-byte scratch; tier, buffer and shape failures occur before weight reads. No allocator profiling, real model, laptop or device result is claimed; this row is not independent acceptance. |
