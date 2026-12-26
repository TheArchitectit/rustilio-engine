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

### Requirement: Stock controls are never replaced or waived
<!-- id: p5-nv-02 -->

The stock P5.1a fixture control and the P5.1b calibration control SHALL remain mandatory. An nvdriver result SHALL NOT substitute for either control, and neither control SHALL be waived because the other arm passes.

#### Scenario: Substitution attempt

- **WHEN** a record offers an nvdriver result in place of a stock control, or waives a stock control
- **THEN** the record is rejected and the stock control row keeps its own status

### Requirement: The result is tri-state
<!-- id: p5-nv-03 -->

A P5 or nvdriver-arm result SHALL be `PASS`, `FAIL` or `NOT_RUN`. `BLOCKED` SHALL be workflow status mapped to `NOT_RUN` with a named blocker. `BEHAVIOR-PENDING` SHALL NOT be used as a gate value. No partial credit SHALL be recorded.

#### Scenario: Blocked workflow status

- **WHEN** the arm cannot execute because approval, hardware or contract is absent
- **THEN** the result is `NOT_RUN` with the blocker named

#### Scenario: Behavior label used as a gate value

- **WHEN** `BEHAVIOR-PENDING` is recorded as a gate result
- **THEN** the record is rejected and replaced with a tri-state result or a `NOT_RUN` disposition

### Requirement: Execution stays on HOLD until separately approved
<!-- id: p5-nv-04 -->

No P5 device execution SHALL occur until the alternate-driver contract and the hardware are separately approved. Until then each affected row SHALL be `NOT_RUN`. A required owner or expiry that is absent SHALL be escalated to the owner named in the D-4 settlement (`openspec/changes/alternate-driver-support/sprint-plan.md`) and SHALL NOT be invented; the `BLOCKED: architect input` marker SHALL NOT be written, because the owner's 2026-12-26 ruling voids it as a decision gate.

#### Scenario: Approval absent

- **WHEN** the alternate-driver contract or the hardware approval is missing
- **THEN** the row is `NOT_RUN` and no device step is dispatched

### Requirement: Failure of the nvdriver arm stops the P5 row
<!-- id: p5-nv-05 -->

A `FAIL` or `NOT_RUN` of the nvdriver arm SHALL stop the P5 row. The row SHALL NOT pass on the stock controls alone, and no qualification claim SHALL be made from a partial run.

#### Scenario: nvdriver arm fails

- **WHEN** the nvdriver arm records `FAIL` or `NOT_RUN`
- **THEN** the P5 row stops and no stock-only pass is recorded

## Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| p5-nv-01 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | NOT_RUN — prose rule (the deliverable includes a same-cell nvdriver `PASS` that does not exist yet): needs an approved same-cell nvdriver device run (no pre-provisioned gpu-nvdriver host; alternate-driver contract and hardware unapproved; hardware HOLD). The dev-cell fixture rows of the supervised bring-up window are not that run and never substitute for it. Owner `rustilio maintainers`, expiry `2027-01-25` (D-4, `alternate-driver-support/sprint-plan.md`); re-review or the first nvdriver cell window, whichever comes first (the D-4 settlement's own trigger, `alternate-driver-support/sprint-plan.md`) |
| p5-nv-02 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | NOT_RUN — prose rule with no executable surface; no approved P5 device run exists (device execution not approved; hardware HOLD) |
| p5-nv-03 | RECORD | `openspec/changes/product-accelerator/specs/accelerated-inference/spec.md`, `openspec/changes/product-accelerator/specs/device-qualification/spec.md` | NOT_RUN — prose rule with no executable surface; no P5 or nvdriver-arm result exists (device execution not approved; hardware HOLD) |
| p5-nv-04 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | NOT_RUN — prose HOLD rule with no executable surface: alternate-driver contract and hardware approval absent (D-REV-4 hardware HOLD). Owner `rustilio maintainers`, expiry `2027-01-25` (D-4, `alternate-driver-support/sprint-plan.md`); re-review or the first nvdriver cell window, whichever comes first (the D-4 settlement's own trigger, `alternate-driver-support/sprint-plan.md`) |
| p5-nv-05 | RECORD | `openspec/changes/product-accelerator/specs/device-qualification/spec.md`, `docs/GPU-PLAN.md` | NOT_RUN — prose rule with no executable surface; no nvdriver arm run exists to fail (device execution not approved; hardware HOLD) |
