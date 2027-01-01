
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: First-pass global core visit with three depth entries
<!-- id: inkling2-first-core-global-01 -->
The bounded CPU proof SHALL execute physical layer 11 on the first pass using independent global Q, K and V depth queries, separate causal history, and the unchanged three-entry MLP bank. It SHALL NOT begin a repeat pass or access its controller tensors.

#### Scenario: Independent global branch evidence
- **WHEN** genuine token positions flow through the first twelve physical layers
- **THEN** their layer-11 depth queries, downstream routed choices, and final outputs are checked against the independent provider-range reference at existing tolerances
- **AND** any raw intermediate deviation stays visible and separate from same-input operator comparisons

#### Scenario: A late fault in the global core visit
- **WHEN** the final convolution range of physical layer 11 fails to read
- **THEN** no staged layer state advances for that token and retry matches an uninterrupted traversal

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-first-core-global-01 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_core_global.rs` `actual_first_core_global_visit_checks_three_queries_and_rolls_back_twelve_layers` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

