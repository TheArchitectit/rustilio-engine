
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Interior layer-19 coda residual
<!-- id: inkling2-coda-continuation-01 -->

The physical layer-19 adapter SHALL keep the four earlier bank states, mix those states plus the current row for attention, add the current row to the attention output, and mix the same bank plus that residual for the routed MLP.

#### Scenario: Actual packed interior coda with controlled inputs

- **WHEN** exact physical layer-19 ranges and the five controlled input groups are used directly or connected to the tested layer-18 output
- **THEN** depth weights, ordered expert IDs, aggregate attention and MLP values and final hidden state SHALL match the independent proof within the stated bounds.

#### Scenario: Unavailable final convolution data

- **WHEN** a late read fails after attention and MLP staging
- **THEN** the isolated layer-19 position SHALL not advance, and retry on valid bytes SHALL reproduce the tested uninterrupted results bitwise.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-coda-continuation-01 | PARTIAL | `src/inkling2/coda_entry.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; independent review and exact source-tree gates open (task 1.3); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

