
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
| inkling2-coda-continuation-01 | PARTIAL | `src/inkling2/coda_entry.rs` | `tests/inkling2_coda19.rs` `packed_interior_coda_keeps_bank_and_adds_current_in_controlled_and_linked_visits` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

