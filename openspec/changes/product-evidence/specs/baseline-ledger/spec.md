
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Baseline ledger pins the immutable evidence tree and separates reference provenance from snapshots
<!-- id: product-evidence-08 -->

The P0 baseline ledger SHALL name one immutable evidence tree, `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`, with its full commit identity, and SHALL record the exact paths and revisions read for every fact. The ledger SHALL NOT treat `258b785db9ba3a2cedd95996c3157655021e5675`, a snapshot document, a branch tip or an uncommitted working tree as the baseline.

#### Scenario: Pinned baseline is reproducible
- **WHEN** a P0 gate or downstream plan reads the ledger
- **THEN** it finds `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` with the full commit identity, the reviewed paths and one evidence class per reference or snapshot, and can reproduce which tree each fact came from

#### Scenario: A docs-only tree or snapshot is offered as baseline
- **WHEN** a request cites `258b785db9ba3a2cedd95996c3157655021e5675`, a historical snapshot, a branch tip or the working tree as the baseline
- **THEN** the ledger records it as evidence or drift, leaves the `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` pin unchanged, and the dependent gate stays `NOT_RUN` until a new dated ledger entry is approved

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-08 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Every ledger reference carries one evidence class
<!-- id: product-evidence-01 -->

It SHALL label each external reference, historical snapshot, branch tip and working-tree observation with source, revision, date and exactly one evidence class drawn from `measured`, `inspected`, `inferred` or `unverified`, and no other evidence class SHALL exist; a coverage state SHALL be a separate field, and `NOT_RUN` SHALL be a gate disposition, never an evidence class.

#### Scenario: An evidence class or path falls outside the contract
- **WHEN** a row carries an evidence class outside `measured`, `inspected`, `inferred` and `unverified`, uses `NOT_RUN` as an evidence class, or carries a host name, account name, absolute private path, serial or topology detail
- **THEN** the row is invalid; the class is corrected to the controlled vocabulary and the operational detail is moved to infra-info before the ledger is accepted

#### Scenario: Distinct evidence classes
- **WHEN** a reference combines a measurement with an inference
- **THEN** split it into two labelled rows, keeping the path and revision on both

### Requirement: The ledger cites repo-relative paths only
<!-- id: product-evidence-02 -->

The ledger SHALL cite repo-relative paths only; host names, account names, absolute private paths, serials and machine topology SHALL be held in infra-info and SHALL NOT appear in a tracked ledger record or its filename.

#### Scenario: An evidence class or path falls outside the contract
- **WHEN** a row carries an evidence class outside `measured`, `inspected`, `inferred` and `unverified`, uses `NOT_RUN` as an evidence class, or carries a host name, account name, absolute private path, serial or topology detail
- **THEN** the row is invalid; the class is corrected to the controlled vocabulary and the operational detail is moved to infra-info before the ledger is accepted

#### Scenario: Private source location
- **WHEN** verification needs an absolute operational path
- **THEN** keep the path in private records and cite only a repository-relative artifact

### Requirement: Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results
<!-- id: product-evidence-09 -->

The portfolio manifest SHALL give each candidate a stable identity `(dev, ino, len, mtime/ctime, whole-file SHA-256 where available, header-coverage state)` and SHALL state apparent size, declared geometry, aliases, unknown fields and admissibility.

#### Scenario: A complete candidate enters a workload contract
- **WHEN** a candidate has a stable identity, the required whole-file verification and declared quality and performance targets
- **THEN** the contract row is admissible for the named workload and its evidence class, coverage state, `declared_at` and minimum sample count are recorded

#### Scenario: Alias counted twice
- **WHEN** two paths share the same device and inode
- **THEN** record the alias and count one asset, not two independent candidates

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-09 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Workload contracts declare their targets and sample count before results
<!-- id: product-evidence-03 -->

Each workload contract SHALL declare its quality target, performance target and minimum sample count before any result is recorded, and SHALL state whether the candidate is complete, partial, absent or rejected. The numeric floor for each cell class is BLOCKED: architect input (see evidence-governance-addenda); while the floor is undeclared the dependent performance gate stays `NOT_RUN`.

#### Scenario: A complete candidate enters a workload contract
- **WHEN** a candidate has a stable identity, the required whole-file verification and declared quality and performance targets
- **THEN** the contract row is admissible for the named workload and its evidence class, coverage state, `declared_at` and minimum sample count are recorded

#### Scenario: Targets declared late
- **WHEN** a target or sample floor is supplied after results
- **THEN** reject the run as qualification evidence and predeclare the next contract

### Requirement: A single sample or a bare header is not performance evidence
<!-- id: product-evidence-04 -->

A single sample SHALL be recorded as a smoke result and SHALL NOT be performance evidence. Header presence, a filename, a quant label or a hardlink alias SHALL NOT be treated as proof of completeness, fit, pairing or usable context.

#### Scenario: A header-only, partial, aliased or absent asset is offered
- **WHEN** only headers, a filename or quant label, a hardlink alias or a partial shard set is available
- **THEN** the row remains header-coverage, partial or rejected, no target is inferred from it, and any dependent gate is `NOT_RUN`

#### Scenario: A single sample is offered as performance evidence
- **WHEN** a claim rests on one sample, or the minimum sample count was not declared before the run
- **THEN** the result is labelled smoke, no percentile band or target is claimed, and the dependent gate is `NOT_RUN`
