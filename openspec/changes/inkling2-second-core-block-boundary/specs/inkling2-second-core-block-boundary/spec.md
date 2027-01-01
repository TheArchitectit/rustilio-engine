
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: First core pass second block boundary
<!-- id: inkling2-second-core-block-boundary-01 -->
The bounded CPU traversal SHALL execute physical layer 12 with three attention inputs and four MLP depth inputs. It SHALL save the incoming layer-11 output at the boundary rather than adding it directly to the outgoing attention branch.

#### Scenario: New retained bank entry at layer 12
- **WHEN** genuine causal token positions enter physical layer 12 from physical layer 11 on the first pass
- **THEN** each query, selected expert and final layer-12 output is checked against the independent exact-range reference at the unchanged tolerance

#### Scenario: Retained bank after the boundary
- **WHEN** the first pass continues through physical layers 13–16
- **THEN** both attention and MLP independently use the saved layer-11 result as the third bank entry alongside the embedding, saved prelude, and live residual

#### Scenario: Late fault in the second block boundary visit
- **WHEN** a required final layer-16 convolution range fails to read
- **THEN** all seventeen staged states remain uncommitted for that token and retry matches an uninterrupted traversal

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-second-core-block-boundary-01 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_second_core_static.rs` `actual_second_static_core_checks_new_boundary_bank_and_atomic_rollback` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

