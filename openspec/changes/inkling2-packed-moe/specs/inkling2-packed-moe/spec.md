
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Bounded Inkling GGUF indexing
<!-- id: inkling2-packed-moe-01 -->
The shared GGUF reader SHALL accept NVFP4 tag 40 with 64-value 36-byte blocks while retaining alignment, bounds and overlap checks on all tensor extents.

#### Scenario: Second actual release-listed family
- **WHEN** the pinned Inkling-2-Mini GGUF index is inspected
- **THEN** every descriptor, tag, offset and extent agrees with an independent reader

#### Scenario: Invalid packed layout
- **WHEN** an NVFP4 row width is not a whole block or the descriptor exceeds the logical object
- **THEN** indexing fails before decoding tensor payloads

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-packed-moe-01 | PARTIAL | `src/gguf.rs`, `src/inkling2.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; every task box is checked but no promotion review record exists; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Checked Inkling routed expert transform
<!-- id: inkling2-packed-moe-02 -->
The Inkling operator SHALL require validated metadata, tensor shapes, physical kinds and finite input before producing a bias-corrected top-k SiTU expert output using the shared backend.

#### Scenario: Actual layer-zero routed experts
- **WHEN** the transform runs on a controlled normalized activation using verified real expert ranges
- **THEN** raw router logits, selected expert IDs, uncorrected normalized routing weights and the combined output agree with the independent reference within declared tolerances

#### Scenario: Missing selected payload
- **WHEN** a required tensor range is unavailable in the range corpus
- **THEN** validation fails rather than substituting sparse bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-packed-moe-02 | PARTIAL | `src/inkling2.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the routed-expert half is asserted only in the ignored real-range test; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

