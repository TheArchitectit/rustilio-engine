## ADDED Requirements

### Requirement: Bounded MiniCPM5 GGUF indexing
<!-- id: minicpm5-packed-moe-01 -->
The shared GGUF reader SHALL index the pinned MiniCPM5-15B-A2.5B pack with alignment, bounds and overlap checks on every tensor extent, accepting the F32, Q4_K and Q6_K kinds the pack declares.

#### Scenario: Third actual release-listed family
- **WHEN** the pinned MiniCPM5 GGUF index is inspected
- **THEN** every descriptor, kind, offset and extent agrees with an independent reader

#### Scenario: Invalid or truncated layout
- **WHEN** a row width is not a whole block or the declared extents do not cover the object
- **THEN** indexing fails before decoding tensor payloads

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-01 | NOT_RUN | `src/gguf.rs` | NOT_RUN - the pinned-index integration test needs the 9.1 GB external artifact; indexing correctness is asserted by the unit fixtures, and the real-range path stays gated until the artifact is present |

### Requirement: Checked MiniCPM5 routed expert transform
<!-- id: minicpm5-packed-moe-02 -->
The MiniCPM5 adapter SHALL require validated architecture, metadata, tensor kinds, shapes and a finite input before producing the bias-selected top-16 sigmoid-weighted expert output plus the shared expert, scaled by `expert_weights_scale`.

#### Scenario: Actual layer-one routed experts
- **WHEN** the transform runs on the pinned deterministic probe over verified real expert ranges
- **THEN** the selected expert ids, the normalized routing weights and the combined output agree with the independent reference within the declared tolerances

#### Scenario: Missing selected payload
- **WHEN** a required tensor range is unavailable
- **THEN** validation fails rather than substituting bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-02 | NOT_RUN | `src/minicpm5.rs` | NOT_RUN - the real-range parity test needs the pinned 9.1 GB artifact; the routing, shape and finiteness checks are unit-tested with synthetic spans |
