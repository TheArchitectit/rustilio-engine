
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
| product-evidence-10 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A NOT_RUN row is blocked or placeholder and never a pass
<!-- id: product-evidence-05 -->

Where a required owner role or expiry is not yet supplied, the `NOT_RUN` row SHALL state `BLOCKED: architect input (see evidence-governance-addenda)` rather than invent one. `BLOCKED` SHALL NOT be a gate value: a gate with a blocking workflow status SHALL be recorded `NOT_RUN` with its blocker, owner role and expiry. `NOT_RUN` SHALL NOT count as a pass.

#### Scenario: A pass is claimed without evidence or with a skip
- **WHEN** a result is blank, marked `SKIP`, or marked `PASS` without the evidence its gate type requires at the recorded head (captured command output for a runtime gate, a reviewer attestation for a documentation-review gate)
- **THEN** the gate record is invalid and the package result is `FAIL` or `NOT_RUN`, never `PASS`

#### Scenario: Owner not supplied
- **WHEN** a blocked check has no assigned owner role or expiry
- **THEN** use the architect-input placeholder and leave the gate NOT_RUN

### Requirement: A PASS records the evidence its gate type produces
<!-- id: product-evidence-06 -->

`PASS` SHALL record the evidence its gate type produces at the recorded head: captured command output for a runtime gate, and inspected evidence for a documentation-review gate — a reviewer attestation naming the reviewer session, the pinned head and the reviewed artifacts — which SHALL NOT be recorded as captured runtime output.

#### Scenario: A documentation-review gate passes or fails
- **WHEN** the gate is a documentation review with no executable command
- **THEN** its `PASS` evidence is inspected evidence — a reviewer attestation naming the reviewer session, the pinned head and the reviewed artifacts — and SHALL NOT be recorded as captured runtime output; a `FAIL` adds a written diagnosis, and a missing attestation or diagnosis makes the record invalid

#### Scenario: Runtime output missing
- **WHEN** a reviewer attests that a runtime command passed without captured output
- **THEN** reject the PASS rather than substitute review for execution

### Requirement: A FAIL retains its evidence and a written diagnosis
<!-- id: product-evidence-07 -->

`FAIL` SHALL retain its evidence (captured output for a runtime gate, the reviewer attestation for a documentation-review gate) and a written diagnosis.

#### Scenario: A documentation-review gate passes or fails
- **WHEN** the gate is a documentation review with no executable command
- **THEN** its `PASS` evidence is inspected evidence — a reviewer attestation naming the reviewer session, the pinned head and the reviewed artifacts — and SHALL NOT be recorded as captured runtime output; a `FAIL` adds a written diagnosis, and a missing attestation or diagnosis makes the record invalid

#### Scenario: Runtime failure diagnosed
- **WHEN** a runtime check returns an error
- **THEN** preserve the original output and diagnosis even if later work succeeds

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
| product-evidence-14 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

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
| product-evidence-15 | RECORD | `openspec/changes/product-evidence/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |
