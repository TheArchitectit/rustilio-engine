# test-evidence — spec delta (proposed)

<!-- test-evidence-discipline (2026-12-31): a discipline change. Requirement text
stays under the strict validator's limit; examples, command shapes and quoted
refusals live in the scenarios, not in the requirement paragraph. -->

## ADDED Requirements

### Requirement: Accepted behavior names the tests executed at the accepted commit
<!-- id: test-evidence-discipline-01 -->

No behavior SHALL be claimed, accepted or released without named tests that were executed and pass at the exact commit. The record SHALL carry a `Tests executed:` section, and every entry SHALL be a repository test file (`tests/x.py`, `tests/x.rs`) or a selector (`tests/x.rs::module::test`), each present in the tree at that commit.

#### Scenario: a record that names executed tests is accepted
- **WHEN** an acceptance record carries a `Tests executed:` section naming a test file and a selector that exist in the accepted tree
- **THEN** the acceptance gate proceeds and the named targets are the executed evidence at that commit

#### Scenario: a record with no such section is refused
- **WHEN** an acceptance record carries no `Tests executed:` section, or an empty one
- **THEN** the acceptance is refused with a message naming the missing section and no acceptance event is written

#### Scenario: a name that is not in the tree is refused
- **WHEN** a record names a test file or selector that does not exist at the accepted commit
- **THEN** the acceptance is refused with a message naming the absent target and the commit

#### Scenario: a selector absent from its file is refused
- **WHEN** a record names `path::selector` whose selector text is not in that file at the accepted commit
- **THEN** the acceptance is refused rather than treating the file name alone as evidence

### Requirement: Behavior that was not executed stays unclaimed and tracked
<!-- id: test-evidence-discipline-02 -->

Behavior that was not executed SHALL be unclaimable and SHALL be recorded as an open finding with a named owner and resolution criteria. A footnote, a plan, a code read or the phrase deliberately not tested SHALL NOT stand in for a result. Each row SHALL carry the label it was observed under — [measured], [inspected], [inferred] or [unverified] — with its command and revision.

#### Scenario: an unexecuted gap becomes an owned finding
- **WHEN** a behavior cannot be claimed because it has not executed in the default check path
- **THEN** an open finding names the gap, its owner, its resolution criteria, its label and the command or revision it rests on

#### Scenario: prose is not a substitute for a result
- **WHEN** a record describes a behavior as deliberately untested, planned or obviously working without an executed test or an owned finding
- **THEN** that behavior is unclaimable and the record is incomplete

#### Scenario: a resolved row states what was measured
- **WHEN** an owner closes a finding
- **THEN** the row names the executed test and the revision that closed it, and no earlier row is edited

### Requirement: The rule authorizes no device, driver or model action
<!-- id: test-evidence-discipline-03 -->

This rule SHALL forbid claiming untested behavior and SHALL NOT require, authorize or imply a device, driver, model, network or runner action. A behavior that cannot execute in the default check path SHALL stay unclaimed with its owner and blocker, never waived, and no CPU product path, serving mode or fallback SHALL be added to make it testable.

#### Scenario: an untestable row stays unclaimed
- **WHEN** a behavior needs a device, driver or model run that the existing holds forbid
- **THEN** the behavior is recorded as untested with an owner and blocker, and no claim, qualification or support statement is made

#### Scenario: no waiver and no fallback
- **WHEN** a change would exempt a behavior from the rule or add a fallback path so it can run on the test phase
- **THEN** the change is refused, because the rule adds no authority and no product backend

### Requirement: Acceptance fails closed on the named tests
<!-- id: test-evidence-discipline-04 -->

The partition gate SHALL refuse a new acceptance whose evidence record names no executed test or names a target absent from the accepted commit, and SHALL report an accepted partition without such names as a gate finding. Enforcement SHALL bind the records made after this rule lands and SHALL NOT red a partition accepted before it. No skip, waive, retry or bypass switch SHALL exist.

#### Scenario: a new acceptance without named tests is refused
- **WHEN** a reviewer accepts a partition after the rule landed with evidence naming no executed test
- **THEN** the gate exits nonzero with a message naming the partition and the missing section, and writes no acceptance event

#### Scenario: the check reports an accepted partition without names
- **WHEN** the claim-ledger check replays a partition accepted after the rule landed whose record names no test
- **THEN** the check prints a `[claim-ledger]` finding naming the partition and reports FAIL

#### Scenario: an earlier acceptance is not reddened
- **WHEN** a partition was accepted before the rule landed
- **THEN** the check reports no test-evidence finding for it, because the rule never reds accepted history

#### Scenario: removing the enforcement reddens its own test
- **WHEN** the enforcement call is removed from the gate
- **THEN** the named refusal test fails, because it asserts the exact gate behaviour rather than a proxy

#### Scenario: there is no bypass switch
- **WHEN** the gate is invoked with any flag or environment variable meant to skip the test-evidence check
- **THEN** the flag does not exist and the check still runs

Rows in this change's [traceability](../traceability.md) carry the state, the
implementation path and the named executed test for each requirement.
