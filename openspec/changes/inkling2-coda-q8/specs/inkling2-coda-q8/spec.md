## ADDED Requirements

### Requirement: Checked Q8_0 coda visit
<!-- id: inkling2-coda-q8-01 -->

Layer 20 SHALL require correctly shaped Q8_0 gate/up and down expert weights without side scales and run the same interior coda rule without changing prior visits.

#### Scenario: Actual packed layer 20

- **WHEN** tested on isolated inputs or linked Rust visits from controlled layer-18 predecessors
- **THEN** the layer SHALL match exact expert order and stay within oracle field bounds.

#### Scenario: Invalid layout or denied late read

- **WHEN** expert shapes or kinds do not match, side scales appear, or the final convolution read fails
- **THEN** binding or stepping SHALL fail, and a failed step SHALL not advance state and SHALL permit bitwise retry.
