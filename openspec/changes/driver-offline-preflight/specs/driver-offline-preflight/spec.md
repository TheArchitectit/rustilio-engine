
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: One preflight before CUDA initialization

The engine SHALL expose a single dispatch-free offline preflight that unifies the existing driver and NVRTC probing, and SHALL run it before any CUDA initialization or device dispatch for an explicit CUDA request.
<!-- id: drv-pf-01 -->

#### Scenario: Preflight precedes initialization

- **WHEN** a CUDA request reaches the backend entry point
- **THEN** the offline preflight runs before any CUDA context, stream, module load, launch or transfer, and its result gates the rest of the path

#### Scenario: Refusal stops the path

- **WHEN** the preflight returns a refusal
- **THEN** the request exits non-zero and no CUDA initialization or dispatch occurs

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-01 | PARTIAL | `src/driver/preflight.rs` | `tests/preflight_ordering.rs` (`preflight_is_announced_before_the_first_context_open`: `Cuda::new`'s traced seam records the preflight before the first context open, and records no context open after a preflight refusal; the recorder delegates to the real preflight and the real context open, so no double stands in for either). Does NOT cover: stream creation, module load, launch or transfer ordering (only the first context open is traced); the device-index and library-presence gates (they run before the seam); the pass branch on a host whose real preflight refuses |


### Requirement: Kernel-driver identity refusal

The preflight SHALL refuse when the observed kernel-driver identity does not satisfy the operator's `RUSTILIO_CUDA_DRIVER` assertion, distinguishing the nvdriver marker from the shared version prefix before classifying.
<!-- id: drv-pf-02 -->

#### Scenario: Required kind is not present

- **WHEN** the operator requires one driver kind and the probe confirms another
- **THEN** the preflight refuses at the driver-identity stage

#### Scenario: Marker versus shared prefix

- **WHEN** the banner carries both the nvdriver marker and the shared version prefix
- **THEN** the marker wins and the host is not misclassified as proprietary

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-02 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs` |


### Requirement: NVRTC generation selection refusal

The preflight SHALL refuse, with no device dispatch, when no ordered NVRTC candidate compiles the kernel source, so an empty candidate set or an all-candidates-failed compilation is reported at the NVRTC-generation stage rather than guessed past. Whether the driver accepts the emitted PTX through a module load needs a device, is not observable without dispatch, and is recorded as the named gap `device-acceptance-not-in-G0` rather than claimed here.
<!-- id: drv-pf-03 -->

#### Scenario: No generation compiles the source

- **WHEN** every ordered NVRTC candidate fails to compile the kernel source
- **THEN** the preflight refuses at the NVRTC-generation stage naming each candidate's blocker

#### Scenario: A compiling candidate is not a device-acceptance claim

- **WHEN** an ordered NVRTC candidate compiles the kernel source
- **THEN** the preflight produces no NVRTC-generation refusal and makes no device-acceptance claim

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-03 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs`, `tests/preflight_bin_test.rs` (compile-success path relies on the `#[ignore]` real-toolkit tests, which need a real toolkit host) |


### Requirement: Explicit pin ordering and fallback decision
<!-- id: drv-pf-04 -->

The preflight SHALL order an explicit `RUSTILIO_NVRTC` pin as the first candidate and never re-sort it (`nvrtc-sel-02`), SHALL refuse at the NVRTC-pin stage when the pinned candidate fails to load or compile rather than advancing to a discovered candidate, exactly as the offline `compile_ada_ptx` (`src/cuda.rs:63-64`) does and as the runtime `select` now also does, and SHALL refuse rather than guess a PTX ISA when no pin is set and no generation is resolvable.

#### Scenario: Pinned candidate fails to compile

- **WHEN** the pinned NVRTC library loads but fails to compile the kernel source
- **THEN** the preflight refuses at the NVRTC-pin stage naming the pin, without advancing to a discovered candidate

(the former divergent runtime fallthrough was the recorded gap `GAP-DRV-07`; its exit is implemented on code and recorded in the companion `nvrtc-pin-first-only` package)

#### Scenario: No pin and no resolvable generation

- **WHEN** no pin is set and no generation can be resolved or compiled
- **THEN** the preflight fails closed naming the blocker rather than guessing a PTX ISA

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-04 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs`, `tests/preflight_error_boundary.rs`, `tests/preflight_bin_test.rs` (compile-success path relies on the `#[ignore]` real-toolkit tests, which need a real toolkit host) |

### Requirement: Unknown or mismatched identity refusal

The preflight SHALL refuse an explicit requirement against an unknown identity or a mismatched kind, and SHALL treat `Require(Unknown)` as an internal error that never passes.
<!-- id: drv-pf-05 -->

#### Scenario: Unreadable identity

- **WHEN** no driver identity is readable and a kind is required
- **THEN** the preflight refuses at the identity stage

#### Scenario: Require unknown

- **WHEN** the policy requires the unknown kind
- **THEN** it is rejected as an internal error and never treated as satisfied

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-05 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs`, `tests/driver.rs` |


### Requirement: Stage-named refusal error

Every preflight refusal SHALL carry a stable stage name from the fixed set (`preflight/driver-identity`, `preflight/nvrtc-generation`, `preflight/nvrtc-pin`, `preflight/identity`) so the failure states where it occurred.
<!-- id: drv-pf-06 -->

#### Scenario: Refusal names its stage

- **WHEN** any of the four refusal families triggers
- **THEN** the returned error names that family's stage

#### Scenario: Pin-stage refusal names the fixed pin stage

- **WHEN** a pin-stage refusal is produced
- **THEN** the error names exactly `preflight/nvrtc-pin`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-06 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs`, `tests/preflight_error_boundary.rs` |


### Requirement: No parity line on refusal

A preflight refusal SHALL emit no parity line, so a refusal cannot be read as a numerical or acceptance result.
<!-- id: drv-pf-07 -->

#### Scenario: Refusal is not a result

- **WHEN** the preflight refuses
- **THEN** the CUDA parity pass line is absent from the output

#### Scenario: Identity-stage refusal also omits the parity line

- **WHEN** the identity stage refuses
- **THEN** the refusal output carries no CUDA parity PASS line

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-07 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs`, `tests/preflight_bin_test.rs` |


### Requirement: No device dispatch on refusal

A preflight refusal SHALL perform no device dispatch -- no context, stream, module load, kernel launch or transfer -- and SHALL be reachable with no CUDA library and no device.
<!-- id: drv-pf-08 -->

#### Scenario: Refusal without a device

- **WHEN** the refusal is exercised on a host with no CUDA library or device
- **THEN** the refusal is produced with no device dispatch

#### Scenario: Refusal after the library-presence gate

- **WHEN** the preflight refuses after the library-presence gate
- **THEN** no context, stream, module load, launch or transfer occurs

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-08 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs` (the no-library/no-device half is asserted by failing_doubles_refuse_without_dispatch; the after-the-library-gate no-context/stream/module-launch/transfer half is structural review only, per the file's coverage map at :27) |


### Requirement: A stale pinned fixture is never accepted

The preflight SHALL refuse a pinned path that no longer names a loadable component, and no fixture or double value SHALL stand in as the resolved selection.
<!-- id: drv-pf-09 -->

#### Scenario: Stale pin

- **WHEN** the pinned NVRTC path no longer resolves to a loadable library
- **THEN** the preflight refuses at the NVRTC-pin stage

#### Scenario: A double never supplies the selection

- **WHEN** a forced-negative double presents a stale pin
- **THEN** the result is a refusal, never a resolved selection (fail-closed doubles only, drv-pf-10)

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-09 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs` |


### Requirement: Doubles are fail-closed only and behind the seam

Each forced-negative path that its seam covers SHALL be exercised under `tests/` behind the injected seam for the surface it covers -- `ProbeSources` for driver-identity refusals -- and a test double SHALL be used only to prove fail-closed, refusal or error-boundary behaviour, never a success, parity or acceptance path. The injectable candidate seam `NvrtcSources` is added, and the NVRTC-pin and NVRTC-generation forced-negative paths sit behind it.
<!-- id: drv-pf-10 -->

#### Scenario: Forced-negative through the seam

- **WHEN** a test forces a mismatched banner or an unreadable identity
- **THEN** it injects through `ProbeSources` under `tests/` and asserts the refusal

#### Scenario: Success through a double

- **WHEN** a passing path is proposed to be exercised through a double
- **THEN** it is rejected and the path is `NOT_RUN` until exercised on the real component

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-10 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs`, `tests/preflight_error_boundary.rs` (the forced-negative-through-the-seam half is asserted; the success-through-a-double rejection and its NOT_RUN policy are structural review only, per :31) |


### Requirement: Explicit CUDA never falls back to CPU

An explicit CUDA request that the preflight refuses SHALL exit non-zero, and the CPU backend SHALL NOT be selected or run in response.
<!-- id: drv-pf-11 -->

#### Scenario: Refusal is not a fallback trigger

- **WHEN** the preflight refuses an explicit CUDA request
- **THEN** the run fails and no CPU compute is performed for it

#### Scenario: Refusal exits non-zero with no substitution

- **WHEN** the preflight refuses an explicit CUDA request
- **THEN** the process exits non-zero and the CPU backend is neither selected nor run for it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-11 | DONE | `src/driver/preflight.rs` | `tests/preflight.rs` (the API Err/no-substitute half is asserted by refusals_are_errors_never_a_substitute; the process exit-non-zero half is asserted by parity_line_absent_from_stdout_on_refusal in the process-boundary test tests/preflight_bin_test.rs:45-48, which is the existing drv-pf-07 marker test and carries no drv-pf-11 whole-token marker; only the no-CPU-substitute clause is structural review) |


### Requirement: Non-fail-closed stubs and fixtures are removed before PASS

Any stub or fixture on the preflight path that is not a fail-closed proof SHALL be removed or replaced before G0 can PASS; the static inventory of candidates is recorded before implementation.
<!-- id: drv-pf-12 -->

#### Scenario: Leftover stub blocks PASS

- **WHEN** a non-fail-closed stub or fixture remains on the preflight path
- **THEN** G0 stays open until it is removed or replaced

#### Scenario: An inventory finding is removed before PASS

- **WHEN** the static inventory records a candidate that is not a fail-closed proof
- **THEN** it is removed or replaced before G0 can PASS

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-pf-12 | RECORD | `openspec/changes/driver-offline-preflight/tasks.md` | NOT_RUN — no executable surface: the static inventory and inspected removal are recorded in the package tasks (inspected, not measured) |

