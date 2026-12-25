## ADDED Requirements

### Requirement: Lane runs only on a pre-provisioned host
<!-- id: drv-lane-01 -->

The nvdriver lane SHALL assert the pinned driver version and the presence of the requested device before it runs any GPU work, and SHALL fail closed when either assertion does not hold.

#### Scenario: Driver version mismatch

- **WHEN** the lane starts on a host whose driver version differs from the pinned version
- **THEN** the lane stops before any GPU work and reports the observed and expected versions

#### Scenario: Device absent

- **WHEN** the lane starts on a host with no visible device
- **THEN** the lane records NOT_RUN with a named owner and executes no GPU step

### Requirement: The lane never installs or loads a driver
<!-- id: drv-lane-02 -->

The lane and the scripts it runs SHALL NOT install a driver package, build or load a kernel module, or restart a driver service.

#### Scenario: Missing prerequisite

- **WHEN** a driver or CUDA runtime prerequisite is missing
- **THEN** the lane reports the missing prerequisite as a blocked NOT_RUN and does not attempt an installation

### Requirement: Lane evidence states what executed
<!-- id: drv-lane-03 -->

Every lane result SHALL record the host, driver version, device, exact command, exit status and whether device execution occurred.

#### Scenario: No device execution

- **WHEN** a lane job completes without executing on a device
- **THEN** its record marks hardware parity as NOT_RUN and does not present the job as hardware acceptance

### Requirement: Support claims name their tested cell
<!-- id: drv-lane-04 -->

Any statement that a driver, device or path is supported or verified SHALL name the tested driver version, device and model path, or SHALL be labelled BEHAVIOR-PENDING or NOT_RUN with an owner.

#### Scenario: Untested combination

- **WHEN** documentation describes a driver and device combination that no recorded run has exercised
- **THEN** the combination is labelled pending or not run, and is not described as supported

### Requirement: Lane promotion is a recorded decision
<!-- id: drv-lane-05 -->

The lane MAY be advisory when first wired, and SHALL become blocking only after a recorded owner decision and a green run on the pinned host.

#### Scenario: Advisory adoption

- **WHEN** the lane is wired ahead of its first green run
- **THEN** its findings are reported without failing the build, and the promotion condition is recorded with an owner

### Requirement: No credentials, keys or firmware in the tree
<!-- id: drv-lane-06 -->

The change SHALL NOT add credentials, private keys, firmware blobs or tokens to any tracked file, and any scanner disposition SHALL name a rule, a path and a reason.

#### Scenario: Scanner false positive

- **WHEN** a scanner reports key-shaped content that is a public digest
- **THEN** the disposition records the rule, the exact path and the reason, and does not disable the rule or exclude a path class
