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

### Requirement: Checked common-backend projection
<!-- id: qwen36-gguf-foundation-02 -->
The engine SHALL dequantize only bounded rows of supported tensor types and prepare an FP32 projection with the existing backend contract.

#### Scenario: Mixed-precision rows agree with reference
- **WHEN** verified rows from the actual published model are decoded and projected
- **THEN** the decoded values and CPU outputs match independent GGUF and numerical references within declared bounds

#### Scenario: Requested rows exceed a tensor or exceed the read budget
- **WHEN** the span is outside the known checked layout or decode limit
- **THEN** no fallback tensor or unbounded allocation is used

### Requirement: Exact routed and shared FFN behavior
<!-- id: qwen36-gguf-foundation-03 -->
The Qwen3.6 feed-forward slice SHALL compute a top-k normalized route, selected expert SwiGLU products and the sigmoid-gated shared expert using the same projection contract and a caller-supplied checked hidden state.

#### Scenario: Actual block-0 output matches independent calculation
- **WHEN** a fixed hidden vector is evaluated using the verified genuine Qwen3.6 tensor ranges
- **THEN** expert IDs match exactly and router logits, gate weights and the combined vector satisfy the declared independent-oracle tolerances

#### Scenario: Selected ranges are unavailable
- **WHEN** verification would read an unfetched span in the range-backed test corpus
- **THEN** the test fails rather than using the carrier's sparse zeroes as weights
