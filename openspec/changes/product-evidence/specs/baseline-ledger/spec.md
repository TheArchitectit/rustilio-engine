## ADDED Requirements

### Requirement: Baseline ledger pins 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 and separates reference provenance from snapshots
The P0 baseline ledger SHALL name one immutable evidence tree, `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`, with its full commit identity, and SHALL record the exact paths and revisions read for every fact. It SHALL label each external reference, historical snapshot, branch tip and working-tree observation with source, revision, date and evidence state, and SHALL NOT treat `258b785db9ba3a2cedd95996c3157655021e5675`, a snapshot document, a branch tip or an uncommitted working tree as the baseline.

#### Scenario: Pinned baseline is reproducible
- **WHEN** a P0 gate or downstream plan reads the ledger
- **THEN** it finds `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` with the full commit identity, the reviewed paths and the label for each reference or snapshot, and can reproduce which tree each fact came from

#### Scenario: A docs-only tree or snapshot is offered as baseline
- **WHEN** a request cites `258b785db9ba3a2cedd95996c3157655021e5675`, a historical snapshot, a branch tip or the working tree as the baseline
- **THEN** the ledger records it as evidence or drift, leaves the `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` pin unchanged, and the dependent gate stays `NOT_RUN` until a new dated ledger entry is approved

### Requirement: Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results
The portfolio manifest SHALL give each candidate a stable identity `(dev, ino, len, mtime/ctime, whole-file SHA-256 where available, header-coverage state)` and SHALL state apparent size, declared geometry, aliases, unknown fields and admissibility. Each workload contract SHALL declare its quality target and performance target before any result is recorded, and SHALL state whether the candidate is complete, partial, absent or rejected. Header presence, a filename, a quant label or a hardlink alias SHALL NOT be treated as proof of completeness, fit, pairing or usable context.

#### Scenario: A complete candidate enters a workload contract
- **WHEN** a candidate has a stable identity, the required whole-file verification and a declared quality and performance target
- **THEN** the contract row is admissible for the named workload and its evidence state and `declared_at` are recorded

#### Scenario: A header-only, partial, aliased or absent asset is offered
- **WHEN** only headers, a filename or quant label, a hardlink alias or a partial shard set is available
- **THEN** the row remains header-coverage, partial or rejected, no target is inferred from it, and any dependent gate is `NOT_RUN`
