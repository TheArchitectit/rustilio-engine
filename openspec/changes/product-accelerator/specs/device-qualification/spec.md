## ADDED Requirements

### Requirement: Device qualification follows recorded safety approval on a stock driver
A qualification run SHALL begin only after a recorded safety approval names the approved host, work window, power-cycle authority, watchdog and restart alert; it SHALL use the pre-provisioned stock vendor driver and SHALL NOT install, load, unload or reset a driver or device. It SHALL execute the stock fixture gate before any model or performance step. The stock fixture gate SHALL PASS; a missing or nonpassing fixture always stops and no model step follows. The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry.

#### Scenario: Normal — approval recorded
- **WHEN** host, window and power-cycle authority are recorded for the cell
- **THEN** the run records identity and executes the stock fixture gate before any model or performance step

#### Scenario: Failure — approval absent
- **WHEN** the approval, window or power-cycle authority is missing
- **THEN** the run stops before any GPU step, records NOT_RUN with the blocker, and leaves the host unchanged

#### Scenario: Missing or nonpassing fixture
- **WHEN** an off-device test supplies a missing, stale, failed or NOT_RUN stock fixture record
- **THEN** calibration is blocked before device assignment, the original result is preserved and no model or performance step is dispatched

### Requirement: Every qualification cell records device and environment identity
A result SHALL record ordinal, name, compute capability, UUID or PCI address, driver version and kind, runtime, toolkit version, source revision, commands and exit status; any unreadable field SHALL be NOT_RUN and SHALL NOT be defaulted.

#### Scenario: Normal — identity recorded
- **WHEN** the run reads its device and environment
- **THEN** the result names each field, the command that produced it and whether device execution occurred

#### Scenario: Failure — unreadable field
- **WHEN** one identity field cannot be read
- **THEN** it is reported NOT_RUN with its blocker and the result is not a qualified cell

### Requirement: The alternate kernel driver is an independent hold, not a prerequisite
Qualification SHALL qualify the stock path without the alternate kernel driver, which SHALL remain an independently blocked hold, SHALL NOT be implemented here and SHALL NOT be cited as qualification evidence.

#### Scenario: Normal — stock cell qualifies
- **WHEN** the stock-driver cell meets its gates
- **THEN** it is recorded as a stock-driver cell while the alternate driver stays HOLD and unclaimed

#### Scenario: Failure — alternate driver demanded
- **WHEN** a step or document requires the alternate driver to pass qualification
- **THEN** it is rejected as out of scope and the stock result is not withheld
