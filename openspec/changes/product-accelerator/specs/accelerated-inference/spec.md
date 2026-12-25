## ADDED Requirements

### Requirement: Backends are interchangeable and explicitly selected
The engine SHALL expose one runtime contract that every accelerator backend implements interchangeably with the CPU reference, and SHALL select a backend only from an explicit request or build feature; a failed or unavailable accelerator SHALL return an error and SHALL NOT silently run the request on another backend.

#### Scenario: Normal — explicit accelerator request
- **WHEN** a request names the accelerator backend and the qualified device is available
- **THEN** the result is produced by that backend and reports the backend and device identity used

#### Scenario: Failure — accelerator unavailable
- **WHEN** the requested accelerator cannot be built, initialized or executed
- **THEN** the request fails with a backend error and no CPU, second device or alternate-driver result is substituted

### Requirement: Real-model device parity precedes any acceleration claim
An accelerator SHALL be described as supporting a model only after that model's real prefill and decode produce matching output on the qualified device: exact deterministic same-artifact token streams, the same stops and EOS, and finite teacher-forced logits within a tolerance declared before the run; file-header metadata SHALL NOT count as proof of completeness, fit, pairing or usable context. The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry.

#### Scenario: Normal — real-model parity
- **WHEN** a declared owned model runs prefill and decode on the qualified device
- **THEN** its token streams, stops, EOS and finite teacher-forced logits match the same-artifact CPU reference within the predeclared tolerance and the result names model, quant, device and revision

#### Scenario: Failure — header-only or partial evidence
- **WHEN** the only evidence is header metadata, a partial-file read or a fixture-only run
- **THEN** the model path is NOT_RUN or BEHAVIOR-PENDING with an owner and is not described as accelerated

### Requirement: Accelerator data transfer is measured for each cell
A transfer result SHALL record host-to-device and device-to-host bytes, operation counts, elapsed time, achieved bandwidth and run-to-run variance for the declared cell; it SHALL NOT substitute vendor peak bandwidth or an unmeasured estimate.

#### Scenario: Normal — measured transfer
- **WHEN** transfer is measured on the qualified cell
- **THEN** the result reports bytes, counts, achieved bandwidth and variance with the command and revision

#### Scenario: Failure — estimate offered as measurement
- **WHEN** a document reports only vendor peak or an unmeasured estimate
- **THEN** it is labelled inferred or unverified and is not a measured transfer result

### Requirement: Multi-device split requires an explicit plan and rollback
Any multi-device execution SHALL be preceded by a written split plan naming the placement, peer-access assumptions, failure handling and a rollback to the single-device or CPU reference path; the engine SHALL fail closed rather than silently change placement.

#### Scenario: Normal — split plan declared
- **WHEN** a multi-device run is proposed
- **THEN** its plan and rollback are recorded before execution and the run reports the placement used

#### Scenario: Failure — split unavailable or failing
- **WHEN** the planned split cannot be established or a device fails mid-run
- **THEN** the run stops with a placement error and the declared rollback is followed explicitly, not by silent fallback
