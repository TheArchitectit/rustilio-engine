# validator-conformance

## ADDED Requirements

### Requirement: Cross-package correction work stays package-aligned and validator-conformant
<!-- id: validator-conformance-corrections-01 -->
Cross-package correction work SHALL be owned here, name target packages and tasks, preserve target requirement ids and behavior, and pass the pinned validator. Citation corrections SHALL follow provenance and use full commit identities or explicit same-repository replay errata.

#### Scenario: Requirement text is shortened without changing behavior
- **WHEN** an existing package requirement exceeds the pinned validator limit
- **THEN** examples and scope detail move into scenarios without minting or reassigning the target requirement id, and the validator passes

#### Scenario: A work item edits multiple packages
- **WHEN** a correction touches more than one package
- **THEN** the owning correction requirement and its task rows enumerate each package and target requirement; the partition does not claim a target package requirement under a different change

#### Scenario: A review citation points to replayed work
- **WHEN** a reviewed commit was replayed during landing
- **THEN** the record uses the live full SHA and labels the old full SHA as pre-rebase history, or states it was not replayed and names its superseding commit

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| validator-conformance-corrections-01 | PARTIAL | `openspec/changes/validator-conformance-corrections/tasks.md` and the package-aligned split/citation records | `openspec validate --all --strict`; citation policy; claim-scope consistency checks at the reviewed landing tip |
