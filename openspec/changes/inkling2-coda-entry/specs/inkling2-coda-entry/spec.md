
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Controlled Inkling first coda visit
<!-- id: inkling2-coda-entry-01 -->

The physical layer-18 adapter SHALL perform sliding attention on the four-state depth mixture, preserve the previous current row as a new depth snapshot without adding it to the post-attention residual, and use the resulting five-state mixture for the MoE branch.

#### Scenario: Checked packed layer with controlled causal bank

- **WHEN** five controlled valid predecessor-state groups are used with the exact external packed ranges
- **THEN** the depth weights, aggregate attention, selected experts, routed values, convolution and hidden result SHALL match the tested independent bounds.

#### Scenario: Late failure and retry

- **WHEN** the final MLP convolution read fails after attention and MoE staging
- **THEN** neither history SHALL advance; retrying valid input SHALL produce the same result as uninterrupted execution.

#### Scenario: Bad predecessor state

- **WHEN** a predecessor row has the wrong shape or has nonfinite values
- **THEN** the isolated adapter SHALL reject it before requesting packed bytes or modifying state.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-coda-entry-01 | PARTIAL | `src/inkling2/coda_entry.rs` | `tests/inkling2_coda18.rs` `actual_coda_entry_commits_only_after_every_stage_on_controlled_predecessors` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

