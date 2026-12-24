## ADDED Requirements

### Requirement: Pinned product comparison
<!-- id: strata-parity-baseline-01 -->
The parity ledger SHALL use an immutable release commit and distinguish release claims, package entries, measured behavior and unverified scope.

#### Scenario: Upstream main moves
- **WHEN** main advances beyond the release commit
- **THEN** existing parity results keep the original release target and the additional upstream delta is recorded separately

#### Scenario: Package exists without run evidence
- **WHEN** the feed lists a package or a kernel compiles offline
- **THEN** neither is recorded as a hardware support pass

### Requirement: Proof before product parity
<!-- id: strata-parity-baseline-02 -->
The project SHALL attach source, exact test inputs, hardware or software conditions, and reproducible results to each accepted family, behavior, backend, platform and performance case without splitting the runtime by family.

#### Scenario: A model starts on new hardware
- **WHEN** the first on-device run completes
- **THEN** repeatable correctness and placement evidence must pass before claiming a supported cell, and performance must be measured separately

#### Scenario: Partial feature cut ships privately
- **WHEN** a cumulative handoff is verified at its pinned tip
- **THEN** only checked milestones advance and any still-open product acceptance is stated
