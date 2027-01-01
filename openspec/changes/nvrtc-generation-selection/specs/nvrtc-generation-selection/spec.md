
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Multi-generation compilation

With no explicit pin set, the CUDA backend SHALL attempt each discoverable
NVRTC generation newest-first, compiling the next only after the previous PTX
is rejected, and load the first PTX the device accepts. With `RUSTILIO_NVRTC`
set the pin is the whole candidate set (`nvrtc-sel-02`, first-only per the
companion `nvrtc-pin-first-only` package).
<!-- id: nvrtc-sel-01 -->

#### Scenario: newer toolkit rejected
- **WHEN** the newest NVRTC emits PTX the driver rejects
- **THEN** the next installed generation is tried and the accepted one is used

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| nvrtc-sel-01 | PARTIAL | `src/nvrtc_compat/mod.rs` | `src/nvrtc_compat/pin_policy_tests.rs` (`unpinned_select_tries_the_next_candidate_after_a_failure`: newest-first compile order, the next candidate compiled only after the previous failure, every blocker retained). Does NOT cover the driver-rejection-then-acceptance half: a double may not supply a compiled PTX or an accepted candidate (td-01), so that half needs a real compiler and device and is `NOT_RUN` |


### Requirement: Explicit override

An explicit `RUSTILIO_NVRTC` library path SHALL be tried before discovery.
<!-- id: nvrtc-sel-02 -->

#### Scenario: operator override
- **WHEN** the variable names a loadable NVRTC
- **THEN** it is the first candidate compiled

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| nvrtc-sel-02 | DONE | `src/nvrtc_compat/mod.rs` | `src/nvrtc_compat/pin_policy_tests.rs`, `src/nvrtc_compat/mod.rs` (failing-pin refusal asserted directly; accepted-pinned-PTX consumption is ordering-only in `mod.rs` tests) |


### Requirement: Observed toolkit

The device description SHALL report the NVRTC generation that produced the
loaded PTX.
<!-- id: nvrtc-sel-03 -->

#### Scenario: description
- **WHEN** a module loads
- **THEN** `check-cuda` reports `nvrtc=<major>.<minor>`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| nvrtc-sel-03 | PARTIAL | `src/cuda.rs`, `src/cuda/tests.rs` | `src/cuda/tests.rs` `description_reports_the_nvrtc_generation` (the `nvrtc=<major>.<minor>` rendering built from the selected toolkit version); a real module load is device-gated and NOT_RUN |


### Requirement: Fail closed

No candidate, no compiling toolkit or no loadable PTX SHALL return an error
naming the blocker and SHALL NOT fall back to CPU.
<!-- id: nvrtc-sel-04 -->

#### Scenario: all generations fail
- **WHEN** every candidate fails to compile or load
- **THEN** the command exits non-zero with the retained errors

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| nvrtc-sel-04 | DONE | `src/nvrtc_compat/mod.rs` | `src/nvrtc_compat/mod.rs` |

