## ADDED Requirements

### Requirement: Multi-generation compilation

The CUDA backend SHALL compile the kernel with every discoverable NVRTC
generation and load the first PTX the device accepts.
<!-- id: nvrtc-sel-01 -->

#### Scenario: newer toolkit rejected
- **WHEN** the newest NVRTC emits PTX the driver rejects
- **THEN** the next installed generation is tried and the accepted one is used

### Requirement: Explicit override

An explicit `RUSTILIO_NVRTC` library path SHALL be tried before discovery.
<!-- id: nvrtc-sel-02 -->

#### Scenario: operator override
- **WHEN** the variable names a loadable NVRTC
- **THEN** it is the first candidate compiled

### Requirement: Observed toolkit

The device description SHALL report the NVRTC generation that produced the
loaded PTX.
<!-- id: nvrtc-sel-03 -->

#### Scenario: description
- **WHEN** a module loads
- **THEN** `check-cuda` reports `nvrtc=<major>.<minor>`

### Requirement: Fail closed

No candidate, no compiling toolkit or no loadable PTX SHALL return an error
naming the blocker and SHALL NOT fall back to CPU.
<!-- id: nvrtc-sel-04 -->

#### Scenario: all generations fail
- **WHEN** every candidate fails to compile or load
- **THEN** the command exits non-zero with the retained errors
