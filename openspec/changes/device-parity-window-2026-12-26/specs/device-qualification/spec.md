## MODIFIED Requirements

### Requirement: Device qualification follows recorded safety approval on a stock driver
<!-- id: device-parity-window-2026-12-26-01 -->

A **qualification run** is every device run other than a supervised fixture-parity device-lane check: any run feeding a P5 gate row, a model-parity, quality or performance claim, every model-workload run and every unattended run. A qualification run SHALL begin only after a recorded safety approval names the approved host, work window, power-cycle authority, watchdog, restart alert and the single-GPU bare-metal envelope; it SHALL use the pre-provisioned stock vendor driver. Qualification device execution SHALL be single-GPU only, bare metal on the approved machine that owns the GPU, with the display on the integrated GPU; no container, VM or passthrough guest is a run target (owner record Section 13 of `openspec/changes/product-evidence/decisions.md`). It SHALL execute the stock fixture gate before any model or performance step. The stock fixture gate SHALL PASS; a missing or nonpassing fixture always stops and no model step follows.

A **supervised fixture-parity device-lane check** is a separate, narrower run class: an owner-supervised, attended, single-GPU run of the stock fixture gate and the declared parity fixtures on the pre-provisioned stock vendor driver, with no model artifact, no performance claim and no unattended execution. It SHALL run only on a host whose run-start readiness is recorded (watchdog loaded and its device node present, no model server ports bound, page-cache mitigation applied before any build, LLM stack off) and it SHALL record device identity (ordinal, name, compute capability, driver version and kind, NVRTC toolkit version) with its parity result; an identity field the engine does not read — including any CUDA runtime version — SHALL be recorded NOT_RUN with its named blocker, never defaulted. Its results SHALL be labelled measured and SHALL name the cell and the driver lane; they SHALL NOT feed a P5 gate row, SHALL NOT be recorded as qualification evidence, and SHALL NOT be cross-credited to the other driver lane (D-REV-3). The owner ruling that admits this class on the dev host is recorded in `openspec/changes/device-parity-window-2026-12-26/design.md`. The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker and owner and expiry.

Neither class SHALL install, load, unload or reset a driver or device; both classes run on the pre-provisioned vendor driver exactly as provisioned.

#### Scenario: Normal — approval recorded

- **WHEN** host, window and power-cycle authority are recorded for the cell
- **THEN** the qualification records identity and executes the stock fixture gate before any model or performance step

#### Scenario: Normal — supervised fixture-parity check

- **WHEN** an owner-supervised single-GPU fixture run starts on the dev host under a recorded readiness record
- **THEN** it records device identity and the parity result, labels them measured, names the cell and driver lane, and claims neither qualification nor performance

#### Scenario: Failure — approval absent or envelope outside the safety approval

- **WHEN** a qualification run's approval, window or power-cycle authority is missing, or the run is not single-GPU bare metal on the approved machine
- **THEN** the run stops before any GPU step, records NOT_RUN with the blocker, refuses multi-GPU or guest qualification execution, and leaves the host unchanged

#### Scenario: Failure — check class escalated beyond its class

- **WHEN** a supervised fixture-parity check is cited as a P5 control, a model-parity result, a performance result, or the other lane's evidence
- **THEN** the citation is rejected and the affected row stays NOT_RUN on its own cell and lane

#### Scenario: Missing or nonpassing fixture

- **WHEN** an off-device test supplies a missing, stale, failed or NOT_RUN stock fixture record
- **THEN** calibration is blocked before device assignment, the original result is preserved and no model or performance step is dispatched

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| device-parity-window-2026-12-26-01 | RECORD | `docs/BENCH.md` | NOT_RUN - the supervised stock fixture-parity window is recorded, but no executed qualification, model-parity or nvdriver result exists. |
