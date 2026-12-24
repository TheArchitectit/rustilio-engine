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
