
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Real layer-zero static sliding attention
<!-- id: inkling2-first-swa-01 -->
The packed Inkling path SHALL run embedding lookup and the physical layer-zero static sliding attention branch through existing backend projections and checked GGUF reads.

#### Scenario: A multi-position sequence exercises real state
- **WHEN** five fixed, valid token IDs are processed in order using the actual packed embedding, static short-convolution and attention ranges
- **THEN** the stage outputs match an independent numerical reference, including the position with all three previous short-convolution lags and the position after the oldest lag is replaced

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-first-swa-01 | PARTIAL | `src/inkling2/swa.rs` | `tests/inkling2_swa.rs` `actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |


### Requirement: Failure atomicity
<!-- id: inkling2-first-swa-02 -->
The attention slice SHALL commit new short-convolution and K/V state only after all arithmetic and required reads succeed.

#### Scenario: Late projection range is missing
- **WHEN** a required later tensor cannot be read
- **THEN** the position and prior history are unchanged and retrying with the complete source reproduces the expected output

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-first-swa-02 | PARTIAL | `src/inkling2/swa.rs` | `tests/inkling2_swa.rs` `actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions` asserts the atomic commit and the denied-range rollback in the same run - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

