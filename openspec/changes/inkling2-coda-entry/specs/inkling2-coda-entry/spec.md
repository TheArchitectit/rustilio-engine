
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
| inkling2-coda-entry-01 | PARTIAL | `src/inkling2/coda_entry.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; independent review and exact-tree acceptance gates open (task 1.3); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

