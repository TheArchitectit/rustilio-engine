## ADDED Requirements

### Requirement: Every gate is PASS, FAIL or NOT_RUN with a named blocker and evidence
A gate record SHALL use a tri-state result and contain a gate id, head, command or check, environment, result in `{PASS, FAIL, NOT_RUN}`, blocker, owner role, expiry of the blocker and evidence path. `BLOCKED` SHALL NOT be a gate value: a gate with a blocking workflow status SHALL be recorded `NOT_RUN` with its blocker, owner role and expiry. `NOT_RUN` SHALL name a blocker, owner role and expiry and SHALL NOT count as a pass. `PASS` SHALL require captured output from the recorded head; `FAIL` SHALL retain the failing output. A blocker, owner role or expiry SHALL NOT be invented.

#### Scenario: A prerequisite is missing
- **WHEN** a gate cannot execute because hardware, authority, artifact or dependency is absent
- **THEN** it is recorded `NOT_RUN` with the named blocker, owner role and expiry, and the package cannot claim green

#### Scenario: A pass is claimed without output or with a skip
- **WHEN** a result is blank, marked `SKIP`, or marked `PASS` without output at the recorded head
- **THEN** the gate record is invalid and the package result is `FAIL` or `NOT_RUN`, never `PASS`

### Requirement: Gate evidence is reproducible at the handed-off head and never weakened
A gate record SHALL bind its command or check, head and environment, and a result from another head or environment SHALL be stale. After a `FAIL`, an agent SHALL NOT retry until green, skip, weaken or edit the gate without a recorded disposition; a changed gate SHALL be a new record with a stated reason.

#### Scenario: Output names a different head
- **WHEN** a gate output names a head or environment other than the one being handed off
- **THEN** the result is not accepted and the gate is re-run or recorded `NOT_RUN`

#### Scenario: A failure is edited away
- **WHEN** a failing gate is retried, skipped or relaxed without a recorded disposition
- **THEN** the gate record is invalid and the original failure remains visible

### Requirement: Safety and support-claim bounds are recorded before execution
The package SHALL record that LLMs are off, that P0 performs no device or driver action, no negative test on a device, no model read or run and no download, and that any future hardware or live-model experiment requires separate authorization. A support claim SHALL name the exact tested cell: model identity, quant, backend, OS and driver, settings and input. Metadata, headers, historical snapshots, prototype slices and unexecuted targets SHALL be labelled non-supporting.

#### Scenario: A support claim lacks a tested cell
- **WHEN** a document claims support from headers, an upstream release, a historical snapshot or a prototype slice
- **THEN** the claim is rejected as non-supporting and recorded as an open gap

#### Scenario: An experiment would touch hardware or a live model
- **WHEN** a task would load a driver or device or run a model
- **THEN** it is outside P0, stays `NOT_RUN`, and needs a separately recorded authorization before it can be planned
