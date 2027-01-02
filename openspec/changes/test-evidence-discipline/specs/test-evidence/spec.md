# test-evidence — spec delta (proposed)

<!-- test-evidence-discipline (2026-12-31): a discipline change. Requirement text
stays under the strict validator's limit; examples, command shapes and quoted
refusals live in the scenarios, not in the requirement paragraph. -->

## ADDED Requirements

### Requirement: Accepted behavior names the tests executed at the accepted commit
<!-- id: test-evidence-discipline-01 -->

No behavior SHALL be claimed, accepted or released without named tests executed and passing at the exact commit, on the check path and on a GPU. The record SHALL carry `Tests executed:` and `GPU tests executed:` sections, and every entry SHALL be a test file, a `path::selector`, or a tracked GPU runner or result present in the tree at that commit.

#### Scenario: a record that names both legs is accepted
- **WHEN** an acceptance record carries a `Tests executed:` entry and a `GPU tests executed:` entry that both exist in the accepted tree
- **THEN** the acceptance gate proceeds and those names are the executed evidence at that commit

#### Scenario: a record with no such section is refused
- **WHEN** an acceptance record carries no `Tests executed:` section, or an empty one
- **THEN** the acceptance is refused with a message naming the missing section and no acceptance event is written

#### Scenario: a check-path leg alone is refused
- **WHEN** a record names executed tests but no `GPU tests executed:` entry
- **THEN** the acceptance is refused: the partition is unaccepted, not accepted with a pending note

#### Scenario: a name that is not in the tree is refused
- **WHEN** a record names a test file, selector, GPU runner or GPU result that does not exist at the accepted commit
- **THEN** the acceptance is refused with a message naming the absent target and the commit

#### Scenario: a selector absent from its file is refused
- **WHEN** a record names `path::selector` whose selector text is not in that file at the accepted commit
- **THEN** the acceptance is refused rather than treating the file name alone as evidence

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| test-evidence-discipline-01 | PARTIAL | `scripts/slice_partitions.py` (`evidence_findings`, accept rows) | `tests/test_slice_ledger.py` `test_accept_takes_a_record_that_names_both_legs`, `test_accept_without_named_tests_is_refused` and `test_accept_refuses_a_test_absent_from_the_tree` |

### Requirement: Behavior that was not executed stays unclaimed and tracked
<!-- id: test-evidence-discipline-02 -->

Behavior that was not executed SHALL be unclaimable and SHALL be recorded as an open finding with a named owner and resolution criteria. A footnote, a plan, a code read or the phrase deliberately not tested SHALL NOT stand in for a result. Each row SHALL carry the label it was observed under — [measured], [inspected], [inferred] or [unverified] — with its command and revision.

#### Scenario: an unexecuted gap becomes an owned finding
- **WHEN** a behavior cannot be claimed because it has not executed in the check path or on a GPU
- **THEN** an open finding names the gap, its owner, its resolution criteria, its label and the command or revision it rests on

#### Scenario: prose is not a substitute for a result
- **WHEN** a record describes a behavior as GPU behavior pending, deliberately untested, planned or obviously working without an executed test or an owned finding
- **THEN** that behavior is unclaimable and the record is incomplete

#### Scenario: a resolved row states what was measured
- **WHEN** an owner closes a finding
- **THEN** the row names the executed test, the leg it ran on and the revision that closed it, and no earlier row is edited

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| test-evidence-discipline-02 | PARTIAL | `scripts/slice_partitions.py` (`evidence_findings`), `scripts/slice_ledger.py` | `tests/test_slice_ledger.py` `test_accept_without_named_tests_is_refused` and `test_no_registry_is_not_run` prove the refusal and the NOT_RUN path; the `[measured]`/`[unverified]` label rule itself is review-time and no test asserts it |

### Requirement: The rule covers supervised GPU tests and architect-directed device work
<!-- id: test-evidence-discipline-03 -->

This rule SHALL cover supervised GPU test execution, and SHALL cover a driver install, a module load, a reset, a reboot, a power cycle, a qualification run, a model download or network access as self-authorized work: the AI sets up its own safeguards and executes. It SHALL NOT imply that a claimed behavior is qualified on hardware that was not run.

#### Scenario: a qualification is not implied
- **WHEN** a record names a passing GPU test at a commit
- **THEN** it supports that test at that commit and claims no qualification, support statement or P5 row beyond what the named run measured

#### Scenario: architect-directed hardware state change
- **WHEN** evidence needs a driver install, module load, reset, reboot or power cycle and the architect has named the host and window and directed the run
- **THEN** the step proceeds on that host in that window and the result is recorded at the exact SHA, with the authorization named in the evidence

### Requirement: GPU-executed evidence is the second mandatory leg
<!-- id: test-evidence-discipline-04 -->

An acceptance SHALL name GPU-executed tests at the same commit, run on a GPU on bare metal under the tracked GPU test procedure. A tooling change with no GPU surface SHALL satisfy the leg with a battery result carrying a full SHA of an ancestor of the accepted commit. A partition missing either leg SHALL be unaccepted, never accepted with a pending note.

#### Scenario: a tooling change cites the standing battery
- **WHEN** an accepted change touches no GPU surface
- **THEN** its `GPU tests executed:` entry names a battery result carrying the full 40-hex SHA of an ancestor of the accepted commit, and that ancestor resolves in the repository

#### Scenario: a dynamic family row names a leaf the runner lists
- **WHEN** a GPU entry names a row the runner builds from a loop variable, such as `fixtures.cuda.bigram`
- **THEN** the leaf must appear in the `for <var> in …` list the runner iterates at that SHA, and a family whose list cannot be parsed is refused

#### Scenario: a GPU result for an unrelated commit is refused
- **WHEN** a GPU entry names a recorded result citing a commit that is not an ancestor of the accepted commit, or citing no full SHA at all
- **THEN** the acceptance is refused, because the leg is evidence for a revision this commit descends from and no other

#### Scenario: the GPU battery runs with the change applied
- **WHEN** the tracked GPU test procedure runs the battery on the platform with this change applied
- **THEN** its result at that commit is the leg, and no device state is changed to obtain it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| test-evidence-discipline-04 | PARTIAL | `scripts/slice_partitions.py` (`evidence_findings`) | `tests/test_slice_ledger.py` `test_accept_without_gpu_tests_is_refused`, `test_accept_refuses_a_cpu_test_file_as_the_gpu_leg`, `test_accept_takes_a_gpu_result_for_an_ancestor_commit`, `test_accept_refuses_a_gpu_result_for_a_non_ancestor_commit` and `test_accept_refuses_a_dynamic_fixture_row_the_runner_lists_nowhere` |

### Requirement: Acceptance fails closed on the named tests
<!-- id: test-evidence-discipline-05 -->

The partition gate SHALL refuse a new acceptance whose record misses a leg or names a target absent from the accepted commit, and SHALL report an accepted partition missing a leg as a gate finding. Enforcement SHALL bind the records made after this rule lands and SHALL NOT red a partition accepted before it. No skip, waive, retry or bypass switch SHALL exist.

#### Scenario: a new acceptance without named tests is refused
- **WHEN** a reviewer accepts a partition after the rule landed with evidence missing either leg
- **THEN** the gate exits nonzero with a message naming the partition and the missing section, and writes no acceptance event

#### Scenario: the check reports an accepted partition without names
- **WHEN** the claim-ledger check replays a partition accepted after the rule landed whose record misses a leg
- **THEN** the check prints a `[claim-ledger]` finding naming the partition and reports FAIL

#### Scenario: an earlier acceptance is not reddened
- **WHEN** a partition was accepted before the rule landed
- **THEN** the check reports no test-evidence finding for it, because the rule never reds accepted history

#### Scenario: removing the enforcement reddens its own test
- **WHEN** the enforcement call or its GPU leg is removed from the gate
- **THEN** the corresponding named refusal test fails, because it asserts the exact gate behaviour rather than a proxy

#### Scenario: there is no bypass switch
- **WHEN** the gate is invoked with any flag or environment variable meant to skip a leg
- **THEN** the flag does not exist and the check still runs

Rows in this change's [traceability](../traceability.md) carry the state, the
implementation path and the named executed test for each requirement.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| test-evidence-discipline-05 | PARTIAL | `scripts/slice_partitions.py` (`evidence_findings`) | `tests/test_slice_ledger.py` `test_accept_refuses_a_selector_absent_from_its_file`, `test_accept_refuses_a_gpu_row_the_runner_does_not_emit`, `test_accept_refuses_a_bare_substring_as_a_gpu_row` and `test_there_is_no_bypass_switch` |
