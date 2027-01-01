
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: All unpadded Inkling output scores
<!-- id: inkling2-full-output-head-01 -->

For a valid normalized activation and finite checked intermediates, the operator SHALL return exactly one softcapped score per unpadded token ID in ascending ID order, plus the shared greedy selection. The operator SHALL request weights in bounded tiles and SHALL NOT request padded output rows.

#### Scenario: Exact full packed vocabulary with controlled activation

- **WHEN** the two tested controlled normalized states are projected with the exact provider ranges
- **THEN** every one of the 200,058 scores per input SHALL match the independently bounded oracle, and both greedy IDs SHALL match exactly.

#### Scenario: Unavailable final tile

- **WHEN** the final weight tile cannot be read after valid earlier tiles
- **THEN** the operator SHALL return an error without returning intermediate scores or a greedy token.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-full-output-head-01 | PARTIAL | `src/inkling2/output_head.rs` | `tests/inkling2_full_output_head.rs` `every_actual_unpadded_inkling_cpu_score_matches_controlled_reference` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

