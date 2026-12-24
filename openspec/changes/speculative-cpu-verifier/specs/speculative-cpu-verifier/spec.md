# Spec delta

## ADDED Requirements

### Requirement: Verifier-confirmed emission

The block path SHALL emit only tokens confirmed by the verifier argmax and
SHALL leave the existing single-token output unchanged when disabled.

#### Scenario: rejected suffix
- **WHEN** a draft token disagrees with the verifier argmax
- **THEN** the verifier token is emitted and every later draft token and its
  state are discarded

### Requirement: Transactional state

A rejected block SHALL leave KV and session position exactly as before, and a
retry SHALL match uninterrupted single-token generation.

#### Scenario: late failure
- **WHEN** a block read or verification fails after partial work
- **THEN** no token is published and the previous state is unchanged

### Requirement: Honest evidence

The gate SHALL report exact IDs and stop reasons, the observed accepted length,
and bytes per emitted token separately from wall-clock samples.

#### Scenario: no gain
- **WHEN** lookup acceptance is zero or compute dominates
- **THEN** the result is recorded as a negative/flat finding, not tuned away
