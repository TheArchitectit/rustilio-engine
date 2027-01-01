
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Atomic last two sliding coda visits
<!-- id: inkling2-coda-tail-static-01 -->

The static tail operator SHALL run physical layers 21 and 22 in order with unscaled Q8_0 experts, unchanged bank, independent histories, and no partial commit on a failed pair.

#### Scenario: Actual packed pair from controlled predecessors

- **WHEN** the pinned provider ranges are used from the independent layer-20 input or after linked Rust visits 18 through 20
- **THEN** each visit SHALL reproduce ordered expert IDs and agree with the independent proof within checked per-field error bounds.

#### Scenario: Final layer-22 read denied

- **WHEN** the final layer-22 MLP convolution bytes are unavailable
- **THEN** neither visit SHALL advance and a retry SHALL reproduce each visit's checked uninterrupted output bitwise.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-coda-tail-static-01 | PARTIAL | `src/inkling2/coda_entry.rs` | `tests/inkling2_coda_tail_static.rs` `atomically_runs_the_last_two_static_q8_coda_visits` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

