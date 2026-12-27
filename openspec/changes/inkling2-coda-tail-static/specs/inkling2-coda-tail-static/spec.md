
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
| inkling2-coda-tail-static-01 | PARTIAL | `src/inkling2/coda_entry.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; independent review and exact isolated/cumulative gates open (task 1.3); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

