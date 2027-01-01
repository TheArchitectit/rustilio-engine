
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Every gate is PASS, FAIL or NOT_RUN with scoped ownership and captured evidence
<!-- id: product-evidence-10 -->

A gate record SHALL use a tri-state result and contain a gate id, head, command or check, environment, result in `{PASS, FAIL, NOT_RUN}` and evidence path. Every `NOT_RUN` row SHALL name an owner role and a reason (its blocker) and SHALL record an expiry, all on `NOT_RUN` rows and on no other row; a `PASS` or `FAIL` row SHALL carry no owner, blocker or expiry, and no row SHALL carry an invented owner, blocker or expiry.

#### Scenario: A prerequisite is missing
- **WHEN** a gate cannot execute because hardware, authority, artifact or dependency is absent
- **THEN** it is recorded `NOT_RUN` with the named blocker, owner role and expiry (or the `BLOCKED: architect input (see evidence-governance-addenda)` placeholder where the owner role or expiry is not yet supplied), and the package cannot claim green

#### Scenario: A pass or fail row carries invented ownership
- **WHEN** a `PASS` or `FAIL` row carries an owner role, blocker or expiry, or any row carries a value that was not supplied by the owner named
- **THEN** the record is invalid; owner, blocker and expiry belong only to `NOT_RUN` rows and are never invented

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-10 | RECORD | `scripts/run-aiggp-gates.sh` | `tests/test_gate_wiring.py` `test_every_gate_report_matches_the_uniform_contract` (one PASS, FAIL or NOT_RUN line per gate with the checked count and the subject and standard digests) |

### Requirement: A NOT_RUN row is blocked or placeholder and never a pass
<!-- id: product-evidence-05 -->

Where a required owner role or expiry is not yet supplied, the `NOT_RUN` row SHALL state `BLOCKED: architect input (see evidence-governance-addenda)` rather than invent one. `BLOCKED` SHALL NOT be a gate value: a gate with a blocking workflow status SHALL be recorded `NOT_RUN` with its blocker, owner role and expiry. `NOT_RUN` SHALL NOT count as a pass.

#### Scenario: A pass is claimed without evidence or with a skip
- **WHEN** a result is blank, marked `SKIP`, or marked `PASS` without the evidence its gate type requires at the recorded head (captured command output for a runtime gate, a reviewer attestation for a documentation-review gate)
- **THEN** the gate record is invalid and the package result is `FAIL` or `NOT_RUN`, never `PASS`

#### Scenario: Owner not supplied
- **WHEN** a blocked check has no assigned owner role or expiry
- **THEN** use the architect-input placeholder and leave the gate NOT_RUN

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-05 | PARTIAL | `scripts/run-aiggp-gates.sh`, `scripts/check-gate-coverage.py` | `tests/test_gate_wiring.py` `test_absent_framework_reports_every_gate_with_a_named_reason` and `tests/test_check_gate_coverage.py` `test_a_gate_that_cannot_run_needs_a_blocker_and_an_owner`, `test_the_same_gate_with_a_blocker_and_an_owner_passes` (a gate that cannot run is NOT_RUN with blocker and owner, never a pass) |

### Requirement: A PASS records the evidence its gate type produces
<!-- id: product-evidence-06 -->

`PASS` SHALL record the evidence its gate type produces at the recorded head: captured command output for a runtime gate, and inspected evidence for a documentation-review gate — a reviewer attestation naming the reviewer session, the pinned head and the reviewed artifacts — which SHALL NOT be recorded as captured runtime output.

#### Scenario: A documentation-review gate passes or fails
- **WHEN** the gate is a documentation review with no executable command
- **THEN** its `PASS` evidence is inspected evidence — a reviewer attestation naming the reviewer session, the pinned head and the reviewed artifacts — and SHALL NOT be recorded as captured runtime output; a `FAIL` adds a written diagnosis, and a missing attestation or diagnosis makes the record invalid

#### Scenario: Runtime output missing
- **WHEN** a reviewer attests that a runtime command passed without captured output
- **THEN** reject the PASS rather than substitute review for execution

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-06 | PARTIAL | `scripts/run-aiggp-gates.sh` | `tests/test_gate_wiring.py` `test_every_gate_report_matches_the_uniform_contract` (every PASS line carries the checked count and the subject and standard digests); the gate-type-specific evidence rule (runtime output versus a review attestation) is review-enforced and no test asserts it |

### Requirement: A FAIL retains its evidence and a written diagnosis
<!-- id: product-evidence-07 -->

`FAIL` SHALL retain its evidence (captured output for a runtime gate, the reviewer attestation for a documentation-review gate) and a written diagnosis.

#### Scenario: A documentation-review gate passes or fails
- **WHEN** the gate is a documentation review with no executable command
- **THEN** its `PASS` evidence is inspected evidence — a reviewer attestation naming the reviewer session, the pinned head and the reviewed artifacts — and SHALL NOT be recorded as captured runtime output; a `FAIL` adds a written diagnosis, and a missing attestation or diagnosis makes the record invalid

#### Scenario: Runtime failure diagnosed
- **WHEN** a runtime check returns an error
- **THEN** preserve the original output and diagnosis even if later work succeeds

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-07 | PARTIAL | `scripts/run-aiggp-gates.sh` | `tests/test_gate_wiring.py` `test_every_gate_report_matches_the_uniform_contract` (a FAIL line keeps its named surfaces and counts beside the failure); a written diagnosis is review-enforced and no test asserts it |

### Requirement: Gate evidence is reproducible at the handed-off head and never weakened
<!-- id: product-evidence-11 -->

A gate record SHALL bind its command or check, head and environment, and a result from another head or environment SHALL be stale. After a `FAIL`, an agent SHALL NOT retry until green, skip, weaken or edit the gate without a recorded disposition; a changed gate SHALL be a new record with a stated reason.

#### Scenario: Output names a different head
- **WHEN** a gate output names a head or environment other than the one being handed off
- **THEN** the result is not accepted and the gate is re-run or recorded `NOT_RUN`

#### Scenario: A failure is edited away
- **WHEN** a failing gate is retried, skipped or relaxed without a recorded disposition
- **THEN** the gate record is invalid and the original failure remains visible

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-11 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Safety and support-claim bounds are recorded before execution
<!-- id: product-evidence-12 -->

The package SHALL record that LLMs are off, that P0 performs no device or driver action, no negative test on a device, no model read or run and no download, and that any future hardware or live-model experiment requires separate authorization. Metadata, headers, historical snapshots, prototype slices and unexecuted targets SHALL be labelled non-supporting.

#### Scenario: An experiment would touch hardware or a live model
- **WHEN** a task would load a driver or device or run a model
- **THEN** it is outside P0, stays `NOT_RUN`, and needs a separately recorded authorization before it can be planned

#### Scenario: Proposed negative device test
- **WHEN** a refusal test would open a device
- **THEN** stop before execution and test only the offline rejection path

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-12 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A support claim names the exact tested cell
<!-- id: product-evidence-13 -->

A support claim SHALL name the exact tested cell: model identity, quant, backend, OS and driver, settings and input.

#### Scenario: A support claim lacks a tested cell
- **WHEN** a document claims support from headers, an upstream release, a historical snapshot or a prototype slice
- **THEN** the claim is rejected as non-supporting and recorded as an open gap

#### Scenario: Cell differs
- **WHEN** only the quant or driver differs from a measured cell
- **THEN** withhold support for the new cell until independently measured

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-13 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A gate result rests on real behavior, never on a double
<!-- id: product-evidence-14 -->

No gate result SHALL rest on a test double for a success, parity, throughput, quality or acceptance claim. A test double SHALL be admissible only as evidence of fail-closed, refusal, negative or error-boundary behavior, and the record SHALL name the behavior proven. Every other double used as evidence SHALL be removed or replaced before the result is accepted.

#### Scenario: A success claim rests on a double
- **WHEN** a document or gate claims success, parity, throughput, quality or acceptance from a mocked, fake, stub or fixture path
- **THEN** the claim is rejected as non-supporting and recorded as an open gap

#### Scenario: A refusal path is proven with a double
- **WHEN** a double proves that an unknown or over-budget input is refused, or another negative or error-boundary behavior
- **THEN** the result is admissible as negative evidence only, labelled as such, and is not used for any success claim

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-14 | RECORD | `tests/claim_double_policy.rs`, `tests/double_scope_policy.rs` | `tests/claim_double_policy.rs` `no_closure_or_evidence_row_rests_a_claim_on_a_double` and `tests/double_scope_policy.rs` `legacy_suites_route_success_through_real_models` |

### Requirement: The definition of done counts tracked gate inputs only
<!-- id: product-evidence-15 -->

The definition of done SHALL count gate inputs held in the tracked tree. A `.devgate/` overlay run SHALL be an optional local extra: its absence SHALL be recorded `NOT_RUN` in the optional local-extras table, outside the definition-of-done gate inventory, and SHALL be neither a pass nor a blocker to done. An overlay run that is present is local supplementary evidence and SHALL NOT upgrade a tracked `NOT_RUN` or `FAIL`.

#### Scenario: An overlay run is absent
- **WHEN** the `.devgate/` overlay was not run for a handoff
- **THEN** the tracked gate inputs remain the audited evidence, the optional row stays `NOT_RUN`, and the package can still meet its definition of done

#### Scenario: An overlay run is present
- **WHEN** the `.devgate/` overlay did run for a handoff and reports extra results
- **THEN** those results are local supplementary evidence, recorded outside the definition-of-done inventory, and cannot upgrade a tracked `NOT_RUN` or `FAIL`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-15 | RECORD | `scripts/check-gate-coverage.py`, `scripts/run-aiggp-gates.sh` | `tests/test_check_gate_coverage.py` `test_a_gate_without_an_entry_is_refused`, `test_an_entry_for_a_gate_the_runner_cannot_select_is_refused` and `test_a_repeated_id_is_refused` (the coverage table counts exactly the tracked gate inputs) |

### Requirement: Live-lane test governance
<!-- id: product-evidence-16 -->
A test that can only pass with a held artifact or a device SHALL be a live-lane row: ignored by default, marked with exactly one live-lane id and declared once in the live-lane manifest. The live-lane plan SHALL refuse an unknown row, pin or cell, a non-opt-in row, a missing artifact variable and an artifact whose size or digest differs from its pin.

#### Scenario: Default build ignores every live row
- **WHEN** the default check path runs with no artifact and no device
- **THEN** every live-lane test is ignored with its reason and the suite needs no model bytes

#### Scenario: Marker and manifest agree
- **WHEN** a live test is added, renamed or relabelled
- **THEN** the policy test fails until the test carries exactly one marker and the manifest declares that row once

#### Scenario: Plan refuses a mismatched artifact
- **WHEN** the named artifact differs in size or digest from its pin
- **THEN** the plan refuses before any execution and names the mismatch

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-16 | PARTIAL | `tests/live_lane_policy.rs`, `tests/support/live_lane.rs`, `tests/live-lane.json` | `tests/live_lane_policy.rs` `every_live_test_is_marked_and_has_exactly_one_row`, `default_gates_never_select_an_ignored_test_or_name_a_model`, `the_detector_separates_live_tests_from_fixture_work`, `a_missing_environment_is_refused`, `a_mismatched_artifact_identity_is_refused`, `an_unknown_row_pin_or_cell_is_refused`, `a_row_that_is_not_opt_in_is_refused` and `an_invalid_budget_or_manifest_is_refused` (the live-lane policy landed; every row stays opt-in and HOLD, so no live row is qualified) |

### Requirement: Repeated-L6 capture runner
<!-- id: product-evidence-17 -->
A capture-gate runner SHALL select its named test by its module-qualified name, SHALL require the harness to report one running and one passed test, and SHALL treat a zero-test run as a failure rather than a pass. Its pinned capture set SHALL be verified before any test runs.

#### Scenario: Real selection
- **WHEN** the runner selects its test with the lib target and the qualified name
- **THEN** the harness reports running 1 test and the runner accepts only that shape

#### Scenario: Zero-test run is refused
- **WHEN** the selection matches no test or the name is unqualified
- **THEN** the runner exits non-zero and does not print a pass line

#### Scenario: Capture pins verified first
- **WHEN** a capture file differs from its pinned digest
- **THEN** the runner stops before Cargo and names the mismatched file

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-17 | PARTIAL | registered follow-up; lands through PT-0030 | NOT_RUN until PT-0030's evidence is reviewed |

### Requirement: Work is pushed before any check runs
<!-- id: product-evidence-18 -->
A check run SHALL run only on a commit that already exists on a remote branch. The engine gate SHALL refuse to start a check sequence when the checkout has local changes, when a branch is ahead of its remote, or when the checked-out commit is on no remote branch.
The work order is: commit and push, record NOT_RUN for each pending check, run the checks on that pushed commit, then commit and push the measured result.

#### Scenario: Local changes refuse the sequence
- **WHEN** a check sequence is started while the checkout has local changes
- **THEN** the gate refuses before any check runs and names the first local change

#### Scenario: A local-only commit refuses the sequence
- **WHEN** a branch is ahead of its remote or the checked-out commit is on no remote branch
- **THEN** the gate refuses and names the branch or the commit

#### Scenario: A pushed clean commit passes
- **WHEN** the checkout is clean and its commit is on a remote branch
- **THEN** the gate passes and the sequence names that commit

#### Scenario: The order is followed
- **WHEN** a change is committed and pushed, its pending checks recorded as NOT_RUN, and the checks then run
- **THEN** the measured result is committed and pushed against that revision and each NOT_RUN row is replaced

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-18 | PARTIAL | `scripts/check-pushed.py`, `scripts/check-before-run.sh` | `tests/test_check_pushed.py` `test_an_unpushed_commit_is_refused`, `test_a_local_change_is_refused`, `test_an_untracked_file_is_refused`, `test_a_branch_ahead_of_its_remote_is_refused` and `test_a_clean_pushed_checkout_with_an_upstream_passes` |

### Requirement: Every gate is accounted for and every dependency rule has a stated reason
<!-- id: product-evidence-19 -->
The repository SHALL carry a gate coverage manifest with one entry per gate in the gate suite: where it runs, in what form, and for a gate that cannot run a named blocker and its owner.
The repository SHALL also carry dependency rules that deny copyleft licences, known vulnerabilities and unsound crates, and state a reason for every advisory it ignores.

#### Scenario: Every gate has an entry
- **WHEN** the coverage manifest is compared with the gate suite
- **THEN** each gate id appears exactly once, and a gate in either file and not the other is refused

#### Scenario: A gate that cannot run is named
- **WHEN** a gate has no enabled detector or lacks its input on this repository
- **THEN** its entry carries the blocker and the owner, so it is reported and never dropped

#### Scenario: An ignored advisory has a reason
- **WHEN** a known advisory is listed as ignored
- **THEN** the entry names the advisory, the dependency path that brings it in, and why it is accepted

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-19 | PARTIAL | `scripts/check-gate-coverage.py` | `tests/test_check_gate_coverage.py` `test_a_matching_table_passes`, `test_a_gate_that_cannot_run_needs_a_blocker_and_an_owner`, `test_an_entry_missing_a_required_field_is_refused` and `test_the_command_reports_not_run_when_an_input_is_missing` |

### Requirement: Pinned dependencies with known advisories are upgraded and the rest stay visible
<!-- id: product-evidence-20 -->
The repository SHALL upgrade pinned dependencies with known security advisories and SHALL keep every remaining advisory visible rather than ignore it.
The pinned serde_json SHALL be at least 1.0.157 and tiny_http at least 0.12.2, with an empty advisory ignore list. An unmaintained crate SHALL be replaced by a maintained drop-in when one exists; otherwise it SHALL be recorded with its dependency path and the reason it is accepted.

#### Scenario: The fixed versions are pinned
- **WHEN** the dependency check runs over every feature
- **THEN** no advisory for serde_json or tiny_http is reported, and the lockfile carries the upgraded versions

#### Scenario: No advisory is hidden
- **WHEN** the advisory check runs with the ignore list empty
- **THEN** every remaining finding is reported and the check fails rather than passing by omission

#### Scenario: The unmaintained crate is replaced
- **WHEN** the dependency check reports an unmaintained crate with a maintained drop-in replacement
- **THEN** every dependency path is switched to the maintained package and the unmaintained package is absent from the lockfile

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-20 | PARTIAL | registered follow-up; lands through PT-0037 | NOT_RUN until PT-0037's evidence is reviewed |

### Requirement: Model licence records name the licence and the use decision
<!-- id: product-evidence-21 -->
A model record SHALL name the licence its files carry, keep a publisher's request distinct from a licence condition, and state the use this project makes of the model.
#### Scenario: The licence is named from the file
- **WHEN** the model record is read
- **THEN** it names Apache 2.0 from the licence file, not a licence the file does not carry

#### Scenario: A request is not a licence condition
- **WHEN** the publisher asks for research-only use while imposing no added condition
- **THEN** the record states the request and the licence separately

#### Scenario: The project's use is recorded
- **WHEN** the record states how the model is used here
- **THEN** it says this project is research, any internal use is for research, and all use of the model is subject to the end user's licence agreement with the model's creator

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-21 | PARTIAL | registered follow-up; lands through PT-0038 | NOT_RUN until PT-0038's evidence is reviewed |

### Requirement: Claims are short leases with a 24-hour stale threshold and an audited lead override
<!-- id: product-evidence-22 -->
A partition claim SHALL be a lease, not ownership. A claim with no activity for 24 hours SHALL be releasable by another session with a reason, and the lead SHALL be able to release a claim before that threshold only through an explicit override that records the reason in the ledger. Active delegated work sessions SHALL still block release, and no claim or override SHALL authorize device, model or driver work.

#### Scenario: A stale claim returns to the pool
- **WHEN** a claim has had no activity for 24 hours
- **THEN** another session can release it with a reason, and the ledger records the release

#### Scenario: The lead overrules an abandoned claim
- **WHEN** the lead releases a claim before the threshold with the override and a reason
- **THEN** the claim returns to proposed and the ledger records the override, the reason and the releasing agent

#### Scenario: An active delegated session still blocks release
- **WHEN** a claim has an active delegated work session
- **THEN** release is refused until that session is closed, even with the override

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-22 | PARTIAL | `scripts/collaboration.py`, `scripts/collaboration_claim.sh` | `tests/test_collaborative_slices_protocol.py` `test_a_claim_is_stale_after_24_hours`, `test_lead_override_releases_a_fresh_claim_and_records_it` and `test_another_agent_cannot_release_a_fresh_claim` |

### Requirement: Claim eligibility does not depend on other work
<!-- id: product-evidence-23 -->
Claim eligibility SHALL NOT depend on another partition or slice being accepted. The registry MAY record depends_on as advisory route metadata, and validation SHALL still report an unknown dependency, but a dependency SHALL NOT make a proposed partition unclaimable. Explicit blocked_on holds and the active-package check SHALL remain enforced.

#### Scenario: Dependent work can be claimed in parallel
- **WHEN** a proposed partition records depends_on on another partition that is not accepted
- **THEN** the partition is claimable, and the dependency remains visible as route metadata

#### Scenario: An unknown dependency is reported without blocking
- **WHEN** a partition records a dependency on an unknown partition
- **THEN** the claim is allowed and the metadata check reports the unknown dependency

#### Scenario: An explicit blocker still holds
- **WHEN** a partition carries a blocked_on entry
- **THEN** the partition is not claimable until the blocker is removed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-evidence-23 | PARTIAL | `scripts/collaboration.py`, `scripts/slice_partitions.py` | `tests/test_collaborative_slices_protocol.py` `test_dependent_partitions_are_claimable_in_either_order`, `test_distinct_partitions_claim_concurrently` and `test_unknown_dependency_is_reported_not_a_traceback` |
