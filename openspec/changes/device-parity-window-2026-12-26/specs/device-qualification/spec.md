## MODIFIED Requirements

### Requirement: Device qualification follows recorded safety approval on a stock driver

A **qualification run** is every device run other than a supervised fixture-parity device-lane check or a supervised driver bring-up window: any run feeding a P5 gate row, a model-parity, quality or performance claim, every model-workload run and every unattended run. A qualification run SHALL begin only after a recorded safety approval names the approved host, work window, power-cycle authority, watchdog, restart alert and the single-GPU VFIO-only disposable-guest envelope; it SHALL use the pre-provisioned stock vendor driver. Qualification device execution SHALL be single-GPU only, inside a VFIO-only disposable guest on approved dedicated hardware. It SHALL execute the stock fixture gate before any model or performance step. The stock fixture gate SHALL PASS; a missing or nonpassing fixture always stops and no model step follows.

A **supervised fixture-parity device-lane check** is a separate, narrower run class: an owner-supervised, attended, single-GPU run of the stock fixture gate and the declared parity fixtures on the pre-provisioned stock vendor driver, with no model artifact, no performance claim and no unattended execution. It SHALL run only on a host whose run-start readiness is recorded (watchdog loaded and its device node present, no model server ports bound, page-cache mitigation applied before any build, LLM stack off) and it SHALL record device identity (ordinal, name, compute capability, driver version and kind, NVRTC toolkit version) with its parity result; an identity field the engine does not read — including any CUDA runtime version — SHALL be recorded NOT_RUN with its named blocker, never defaulted. Its results SHALL be labelled measured and SHALL name the cell and the driver lane; they SHALL NOT feed a P5 gate row, SHALL NOT be recorded as qualification evidence, and SHALL NOT be cross-credited to the other driver lane (D-REV-3). The owner ruling that admits this class on the dev host is recorded in `openspec/changes/device-parity-window-2026-12-26/design.md`. The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker and owner and expiry.

A **supervised driver bring-up window** is a third run class: an owner-authorized, attended, single-device window on the product-qualification cell in which one lane's kernel driver may be installed, loaded, exercised by the stock fixture gate and replaced — the only class permitted to change the driver in use. It SHALL run only under the recorded run-start readiness this requirement defines for the fixture-parity class, with no display session holding the device and no model-server ports bound; with no model artifact and no performance or model-parity claim; every device-opening command SHALL carry its own bounded timeout in the foreground, and a timeout termination SHALL stop the window and SHALL NOT be retried inside it; it SHALL NOT reboot, power-cycle, reset the device through sysfs or setpci, or trace the replaced driver; it SHALL name the lane in use, the module identity the lane reports (loaded module present and the other lane's module names exactly absent) and the rollback path (the vendor's documented installer) before the swap, and SHALL restore the stock driver and record the restoration when the window closes. Its results SHALL be labelled measured and SHALL name the cell and the driver lane; they SHALL NOT be quoted as a performance result or a model-parity result, SHALL NOT feed a P5 gate row, SHALL NOT be recorded as qualification evidence and SHALL NOT be cross-credited to the other lane (D-REV-3). The owner ruling that admits this class on the dev host is recorded in `openspec/changes/device-parity-window-2026-12-26/design.md`.

The qualification and fixture-parity classes SHALL NOT install, load, unload or reset a driver or device; those two classes run on the pre-provisioned vendor driver exactly as provisioned.

#### Scenario: Normal — approval recorded

- **WHEN** host, window and power-cycle authority are recorded for the cell
- **THEN** the qualification records identity and executes the stock fixture gate before any model or performance step

#### Scenario: Normal — supervised fixture-parity check

- **WHEN** an owner-supervised single-GPU fixture run starts on the dev host under a recorded readiness record
- **THEN** it records device identity and the parity result, labels them measured, names the cell and driver lane, and claims neither qualification nor performance

#### Scenario: Normal — supervised driver bring-up

- **WHEN** an owner-authorized attended bring-up window installs a lane's driver on the qualification cell, under a recorded readiness record, module identity and rollback path
- **THEN** every device-opening command runs bounded in the foreground, the parity result is labelled measured for the named cell and lane, and the stock driver is restored and recorded when the window closes

#### Scenario: Failure — approval absent or envelope outside the safety approval

- **WHEN** a qualification run's approval, window or power-cycle authority is missing, or the run is not inside the approved single-GPU VFIO-only disposable guest
- **THEN** the run stops before any GPU step, records NOT_RUN with the blocker, refuses bare-metal or multi-GPU qualification execution, and leaves the host unchanged

#### Scenario: Failure — check class escalated beyond its class

- **WHEN** a supervised fixture-parity check or a supervised driver bring-up window is cited as a P5 control, a model-parity result, a performance result, or the other lane's evidence
- **THEN** the citation is rejected and the affected row stays NOT_RUN on its own cell and lane

#### Scenario: Missing or nonpassing fixture

- **WHEN** an off-device test supplies a missing, stale, failed or NOT_RUN stock fixture record
- **THEN** calibration is blocked before device assignment, the original result is preserved and no model or performance step is dispatched
