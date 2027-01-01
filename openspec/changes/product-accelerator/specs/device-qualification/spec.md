
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Device qualification follows recorded safety approval on a stock driver
<!-- id: product-accelerator-14 -->

A qualification run SHALL begin only after a recorded safety approval names the approved host, work window, power-cycle authority, watchdog, restart alert and the single-GPU bare-metal envelope; it SHALL use the pre-provisioned stock vendor driver and SHALL NOT install, load, unload or reset a driver or device.

#### Scenario: Normal — approval recorded
- **WHEN** host, window and power-cycle authority are recorded for the cell
- **THEN** the run records identity and executes the stock fixture gate before any model or performance step

#### Scenario: Failure — approval absent or envelope outside the safety approval
- **WHEN** the approval, window or power-cycle authority is missing, or the run is not single-GPU bare metal on the approved machine
- **THEN** the run stops before any GPU step, records NOT_RUN with the blocker, refuses multi-GPU or guest execution, and leaves the host unchanged

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-14 | RECORD | `openspec/changes/product-accelerator/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Device execution stays single-GPU and bare metal
<!-- id: product-accelerator-05 -->

Device execution SHALL be single-GPU only, bare metal on the approved machine that owns the GPU, with the display on the integrated GPU, and multi-GPU device work SHALL be forbidden. No container, VM or passthrough guest is a run target; the owner record of `openspec/changes/product-evidence/decisions.md` Section 13 retires the earlier disposable-guest requirement.

#### Scenario: Failure — approval absent or envelope outside the safety approval
- **WHEN** the approval, window or power-cycle authority is missing, or the run is not single-GPU bare metal on the approved machine
- **THEN** the run stops before any GPU step, records NOT_RUN with the blocker, refuses multi-GPU or guest execution, and leaves the host unchanged

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-05 | NOT_RUN | `scripts/run-gpu-workload.sh` | NOT_RUN - single-GPU bare-metal execution is a run-time cell rule; the tree carries the runner but no run, so no test asserts it |

### Requirement: The stock fixture gate passes before any model step
<!-- id: product-accelerator-06 -->

It SHALL execute the stock fixture gate before any model or performance step. The stock fixture gate SHALL PASS; a missing or nonpassing fixture always stops and no model step follows. The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry.

#### Scenario: Missing or nonpassing fixture
- **WHEN** an off-device test supplies a missing, stale, failed or NOT_RUN stock fixture record
- **THEN** calibration is blocked before device assignment, the original result is preserved and no model or performance step is dispatched

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-06 | PARTIAL | `scripts/run-gpu-tests.sh`, `src/local_chat_api/device.rs` | `tests/device_selection.rs` `the_usage_names_the_device_index_of_both_reference_models`, `a_malformed_device_index_is_refused_by_name`, `a_requested_device_never_becomes_a_ready_reference_listener` and `a_run_without_a_device_index_reaches_the_artifact_gate`; the stock fixture gate itself needs the device cell and is NOT_RUN |

### Requirement: Every qualification cell records device and environment identity
<!-- id: product-accelerator-15 -->

A result SHALL record ordinal, name, compute capability, UUID or PCI address, driver version and kind, runtime, toolkit version, source revision, commands and exit status; any unreadable field SHALL be NOT_RUN and SHALL NOT be defaulted.

#### Scenario: Normal — identity recorded
- **WHEN** the run reads its device and environment
- **THEN** the result names each field, the command that produced it and whether device execution occurred

#### Scenario: Failure — unreadable field
- **WHEN** one identity field cannot be read
- **THEN** it is reported NOT_RUN with its blocker and the result is not a qualified cell

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-15 | RECORD | `openspec/changes/product-accelerator/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: The alternate kernel driver requires its own approval and cell
<!-- id: product-accelerator-16 -->

The alternate kernel driver SHALL remain a separately approved track with its own contract, hardware and qualification cell; it SHALL NOT be installed, built or loaded by this package, and a stock PASS SHALL NOT be read as approval for it. Its approval SHALL NOT be inferred from, and its evidence SHALL NOT replace, the stock P5.1a and P5.1b controls.

#### Scenario: Normal — separate approval recorded
- **WHEN** the alternate-driver contract and its hardware are separately approved
- **THEN** the arm may run on its own approved cell; until then it stays blocked and unclaimed

#### Scenario: Failure — approval inferred or stock substituted
- **WHEN** a document treats a stock PASS as approval for the alternate arm, or drops the stock controls because the arm is approved
- **THEN** the claim is rejected and the affected row returns to NOT_RUN with the blocker named

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-16 | RECORD | `openspec/changes/product-accelerator/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Every P5 qualification requires a same-cell alternate-driver pass alongside stock controls
<!-- id: product-accelerator-17 -->

Every P5 qualification SHALL require a current same-cell nvdriver PASS in addition to the stock P5.1a and P5.1b controls, which SHALL never be replaced (D-REV-4; p5-nv-01, p5-nv-02). "Current" means the run-start identity was verified at the evidence write and the handoff; a frozen SHA or an earlier run is not current.

#### Scenario: Normal — both arms pass on one cell
- **WHEN** the stock control and the same-cell nvdriver fixture both PASS on the same cell
- **THEN** the row may pass on that cell only, with no cross-credit between arms

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-17 | RECORD | `openspec/changes/product-accelerator/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: The two driver arms never cross-credit
<!-- id: product-accelerator-07 -->

The two arms SHALL NOT cross-credit, and failure of the alternate-driver arm SHALL stop the row (p5-nv-05). The alternate arm SHALL run only on its separately approved pre-provisioned cell and SHALL NOT install, build or load a driver.

#### Scenario: Failure — alternate arm fails or is absent
- **WHEN** the alternate arm fails, is missing, or is taken from another cell
- **THEN** the row stops as FAIL or NOT_RUN with the blocker named, and the stock result is neither withheld nor cross-credited

### Requirement: Alternate-driver execution is blocked until approved
<!-- id: product-accelerator-08 -->

Execution SHALL stay blocked until that contract and hardware are separately approved. The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, and owner and expiry SHALL never be invented — where a required value is unset, record `BLOCKED: architect input (see evidence-governance-addenda)`.

#### Scenario: Blocked — contract or hardware unapproved
- **WHEN** the alternate-driver contract or its hardware is not separately approved
- **THEN** the row is NOT_RUN with the named blocker and no device step runs
