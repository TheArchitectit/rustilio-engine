
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Explicit CUDA request fails closed
<!-- id: drv-sel-01 -->

When a run explicitly requests the CUDA backend and any stage of that backend cannot be constructed or used, the engine SHALL return a backend error and SHALL NOT produce a result from the CPU backend.

#### Scenario: Driver library is absent

- **WHEN** a CUDA run is requested and the CUDA driver library cannot be loaded
- **THEN** the process exits non-zero with a diagnostic that names the missing driver library and states that no CPU fallback was used

#### Scenario: Device initialization fails

- **WHEN** a CUDA run is requested and device initialization, PTX loading, kernel lookup or launch returns an error
- **THEN** the process exits non-zero with a diagnostic naming the failing stage, and no tokens, logits or partial output are returned

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-01 | PARTIAL | `src/cuda.rs`, `src/driver.rs`, `src/driver/probe.rs` | NOT_RUN — no test asserts either scenario: the driver-library-absent diagnostic and the device-init/PTX/kernel failure stage diagnostics are untested; the device path needs the GPU runner (not enrolled) and builds are paused (page-cache investigation) |


### Requirement: CPU is never substituted for an unavailable CUDA backend
<!-- id: drv-sel-02 -->

The engine SHALL NOT select the CPU backend, or run CPU compute, in response to any CUDA availability or execution failure.

#### Scenario: No visible device

- **WHEN** a CUDA run is requested on a host with no visible CUDA device
- **THEN** the run fails with a backend error and the CPU reference path is not executed for that request

#### Scenario: Unsupported compute capability

- **WHEN** a CUDA run is requested on a device whose compute capability the embedded kernel was not assembled for
- **THEN** the run fails with a capability diagnostic rather than falling back

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-02 | PARTIAL | `src/cuda.rs`, `src/driver.rs` | NOT_RUN — needs the GPU runner (not enrolled): no test asserts the no-visible-device or unsupported-compute-capability paths (no device seam exists; the preflight tests cover driver identity and NVRTC selection only); builds paused (page-cache investigation) |


### Requirement: Selection is explicit in the build
<!-- id: drv-sel-03 -->

A binary built without the CUDA feature SHALL reject a CUDA request with a rebuild diagnostic instead of running the request on another backend.

#### Scenario: CUDA requested from a CPU-only build

- **WHEN** a CUDA command is invoked on a binary built without the CUDA feature
- **THEN** the command fails with a diagnostic naming the missing feature and performs no model work

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-03 | DONE | `src/main.rs` | `tests/cli.rs` |


### Requirement: Probe reports only observed runtime facts
<!-- id: drv-sel-04 -->

A backend probe SHALL report the device ordinal, device name, compute capability, driver version and CUDA runtime version it actually observed, and SHALL report any unreadable fact as NOT_RUN rather than supplying a default.

#### Scenario: Successful probe

- **WHEN** the probe initializes the requested device successfully
- **THEN** its output carries the observed ordinal, name, compute capability, driver version and runtime version, each read from the host rather than assumed

#### Scenario: Unreadable fact

- **WHEN** one probed fact cannot be read on the host
- **THEN** that fact is reported as NOT_RUN with the blocker named, and the probe does not fabricate a value

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-04 | PARTIAL | `src/cuda.rs`, `src/driver.rs`, `src/driver/probe.rs`, `docs/review-2026/audit/driver.md` | NOT_RUN — implementation is not met as written (tracked driver audit item 3): the probe reports the device ordinal, device name, compute capability, driver kind/source and the NVRTC generation, but never the driver version or a CUDA runtime version, and there is no per-fact NOT_RUN report; no test asserts the five observed device facts; doubles cannot stand in for an observed probe fact (D-REV-2); builds paused (page-cache investigation) |


### Requirement: Probe failure is distinguishable from parity failure
<!-- id: drv-sel-05 -->

A probe that cannot initialize its device SHALL fail with a selection diagnostic and SHALL NOT emit a parity verdict.

#### Scenario: Selection failure is not a numerical mismatch

- **WHEN** the probe fails before any kernel executes
- **THEN** the parity pass line is absent from its output and the exit status is non-zero

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-05 | PARTIAL | `src/cuda.rs` | NOT_RUN — no test asserts a probe that cannot initialize its device; the preflight-bin refusal test covers pre-kernel selection refusals under drv-pf-07 and never reaches the device probe, so the scenario's WHEN (probe failure) is unexercised; needs the GPU runner (not enrolled) or a probe seam; builds paused (page-cache investigation) |


### Requirement: Selection performs no host driver mutation
<!-- id: drv-sel-06 -->

No selection, probe or failure path SHALL install, load, unload or reset a driver, kernel module or device.

#### Scenario: Failure path leaves the host unchanged

- **WHEN** selection or probe fails
- **THEN** no driver package is installed, no kernel module is loaded or removed, no service is restarted and no device reset is issued

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-sel-06 | PARTIAL | `src/cuda.rs`, `src/driver.rs`, `src/driver/probe.rs` | NOT_RUN — no test drives a selection, probe or failure path to assert that no driver install, module load/unload, service restart or device reset is issued (the static lane policy test scans only workflows and scripts); builds paused (page-cache investigation) |

