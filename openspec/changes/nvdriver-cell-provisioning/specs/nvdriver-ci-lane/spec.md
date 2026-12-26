## MODIFIED Requirements

### Requirement: Lane runs only on a pre-provisioned host
<!-- id: drv-lane-01 -->

The nvdriver lane SHALL assert the expected driver version and the presence of
the requested device before it runs any GPU work, SHALL require a readiness
record naming the watchdog, switched PDU, restart alerts, owner, window and
recovery authority before any GPU work, and SHALL fail closed when any
assertion does not hold.

#### Scenario: Readiness record present

- **WHEN** the lane starts on a pre-provisioned host
- **THEN** a readiness record naming the watchdog, switched PDU, restart alerts, owner, window and recovery authority exists before any GPU work

#### Scenario: Driver version mismatch

- **WHEN** the lane starts on a host whose driver version differs from the expected version
- **THEN** the lane stops before any GPU work and reports the observed and expected versions

#### Scenario: Device absent

- **WHEN** the lane starts on a host with no visible device
- **THEN** the lane records NOT_RUN with a named owner and executes no GPU step
