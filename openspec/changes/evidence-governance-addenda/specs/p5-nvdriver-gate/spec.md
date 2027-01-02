
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Every P5 qualification requires a current same-cell nvdriver PASS
<!-- id: p5-nv-01 -->

Every P5 qualification SHALL require a current nvdriver `PASS` recorded on the same GPU cell as the qualification. The `PASS` SHALL be in addition to the stock P5.1a and P5.1b controls and SHALL never replace them. "Current" means the run-start identity was verified at the evidence write and the handoff; a frozen SHA or an earlier run is not current.

#### Scenario: nvdriver arm absent

- **WHEN** a P5 row has no same-cell nvdriver `PASS`
- **THEN** the row is `NOT_RUN`

#### Scenario: Identity drift

- **WHEN** the nvdriver source identity advanced after the run start
- **THEN** the `PASS` is not current and the row is `NOT_RUN` until the arm is re-run and re-verified

#### Scenario: Present-tense measured claim

- **WHEN** a document states a present-tense measured accelerator capability
- **THEN** it is supported only by a fresh same-cell nvdriver `PASS`, or it is relabelled `NOT_RUN` or unverified

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| p5-nv-01 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that every P5 qualification additionally requires a current same-cell nvdriver PASS, in addition to and never replaced by the stock controls. No qualification has run and the row stays RECORD. |


### Requirement: Stock controls are never replaced or waived
<!-- id: p5-nv-02 -->

The stock P5.1a fixture control and the P5.1b calibration control SHALL remain mandatory. An nvdriver result SHALL NOT substitute for either control, and neither control SHALL be waived because the other arm passes.

#### Scenario: Substitution attempt

- **WHEN** a record offers an nvdriver result in place of a stock control, or waives a stock control
- **THEN** the record is rejected and the stock control row keeps its own status

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| p5-nv-02 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that the stock P5.1a/b controls remain mandatory, are never replaced by an alternate result and are never waived. No qualification has run and the row stays RECORD. |


### Requirement: The result is tri-state
<!-- id: p5-nv-03 -->

A P5 or nvdriver-arm result SHALL be `PASS`, `FAIL` or `NOT_RUN`. `BLOCKED` SHALL be workflow status mapped to `NOT_RUN` with a named blocker. `BEHAVIOR-PENDING` SHALL NOT be used as a gate value. No partial credit SHALL be recorded.

#### Scenario: Blocked workflow status

- **WHEN** the arm cannot execute because approval, hardware or contract is absent
- **THEN** the result is `NOT_RUN` with the blocker named

#### Scenario: Behavior label used as a gate value

- **WHEN** `BEHAVIOR-PENDING` is recorded as a gate result
- **THEN** the record is rejected and replaced with a tri-state result or a `NOT_RUN` disposition

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| p5-nv-03 | PASS | `tests/test_gate_values.py` | `tests.test_gate_values` (4 tests) enforces the rule over the tracked P5/nvdriver-arm result surfaces: no non-gate label is recorded as a result, result cells stay in the tri-state, and every BLOCKED workflow status names its blocker. `openspec/changes/product-evidence/gate-contract.md` Sec. 1 states the rule the tests enforce; the gap-manifest entry binds the test with its sha256. No P5 qualification has run and the rule governs no qualified result yet - the row closes the RULE enforcement, not a qualification. |


### Requirement: Execution is self-authorized work the AI runs on the named cell
<!-- id: p5-nv-04 -->

P5 device execution SHALL proceed as self-authorized work: the AI sets up its own safeguards and executes on the named cell. Until that
direction each affected row SHALL be `NOT_RUN`. A required owner or expiry that
is absent SHALL be recorded as `BLOCKED: architect input (see
evidence-governance-addenda)` and SHALL NOT be invented.

#### Scenario: Self-authorized execution

- **WHEN** the AI has prepared safeguards and named the cell and window
- **THEN** the device step is dispatched on that cell and the row records the
  measured result at the exact SHA

#### Scenario: Direction absent

- **WHEN** the architect has not named the contract, the cell or the window
- **THEN** the row is `NOT_RUN` and no device step is dispatched

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| p5-nv-04 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that the alternate path is self-authorized work the AI runs on the named cell, and that the plan itself confers no direction. The row stays RECORD until a run executes. |


### Requirement: Failure of the nvdriver arm stops the P5 row
<!-- id: p5-nv-05 -->

A `FAIL` or `NOT_RUN` of the nvdriver arm SHALL stop the P5 row. The row SHALL NOT pass on the stock controls alone, and no qualification claim SHALL be made from a partial run.

#### Scenario: nvdriver arm fails

- **WHEN** the nvdriver arm records `FAIL` or `NOT_RUN`
- **THEN** the P5 row stops and no stock-only pass is recorded

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| p5-nv-05 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that a P5 qualification cannot complete while the nvdriver arm is blocked, so a failed or absent nvdriver arm stops the P5 row. No qualification has run and the row stays RECORD. |

