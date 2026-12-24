## ADDED Requirements

### Requirement: Atomic controlled coda and head
<!-- id: inkling2-coda-head-link-01 -->

The Rust coda/head step SHALL stage every coda layer and final depth mix before committing and SHALL also complete all requested unpadded vocabulary projection tiles before committing.

#### Scenario: Actual packed head on controlled coda output

- **WHEN** visits 18 through 23 begin from controlled predecessor states and the final head is run on the pinned provider bytes
- **THEN** all tested depth and requested vocabulary values SHALL match the independent proof within checked bounds, with exact greedy winners.

#### Scenario: Missing final depth or output data

- **WHEN** normalization or the last requested output tile cannot be read
- **THEN** no coda causal state SHALL advance and a subsequent retry SHALL match uninterrupted checked outputs bitwise.

#### Scenario: Scores not requested

- **WHEN** full vocabulary scores are not requested
- **THEN** depth mix and normalization SHALL complete without reading projection rows.
