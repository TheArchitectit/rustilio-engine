
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## MODIFIED Requirements

### Requirement: Multi-generation compilation

With no explicit pin set, the CUDA backend SHALL attempt each discoverable NVRTC generation newest-first, compiling the next only after the previous PTX is rejected, and load the first PTX the device accepts. With `RUSTILIO_NVRTC` set, the pin is the whole candidate set and no discovered generation is compiled beside it or after it (the explicit-override requirement below).
<!-- id: nvrtc-sel-01 -->

#### Scenario: newer toolkit rejected
- **WHEN** no pin is set and the newest NVRTC emits PTX the driver rejects
- **THEN** the next installed generation is tried and the accepted one is used

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| nvrtc-sel-01 | PARTIAL | `src/nvrtc_compat/mod.rs` | `src/nvrtc_compat/pin_policy_tests.rs` (`unpinned_select_tries_the_next_candidate_after_a_failure`: with no pin, newest-first compile order, the next candidate compiled only after the previous failure, every blocker retained). Does NOT cover the driver-rejection-then-acceptance half: a double may not supply a compiled PTX or an accepted candidate (td-01), so that half needs a real compiler and device and is `NOT_RUN` |


### Requirement: Explicit override

When `RUSTILIO_NVRTC` is set the pinned library SHALL be the whole candidate set: it SHALL be attempted alone, SHALL NOT be re-sorted, and no discovered candidate SHALL be compiled or loaded beside it or after it. A pin that fails to load, fails to compile, or whose PTX the device rejects SHALL return an error naming the pin and the retained blocker without trying any discovered candidate. With no pin set, the ordered newest-first discovery iteration SHALL be unchanged.
<!-- id: nvrtc-sel-02 -->

#### Scenario: Pinned library is the only attempt

- **WHEN** `RUSTILIO_NVRTC` names a library and discovery would also find one or more candidates
- **THEN** the pinned library is attempted alone, discovery is not consulted, and an accepted pinned PTX is used

#### Scenario: Pinned failure never advances to a discovered candidate

- **WHEN** the pinned library fails to compile or its PTX is rejected by the device
- **THEN** the selection returns the first-only pin refusal naming the pin and its blocker, and no discovered candidate is compiled or loaded

#### Scenario: Unpinned iteration is unchanged

- **WHEN** `RUSTILIO_NVRTC` is unset
- **THEN** the ordered newest-first discovery candidates are attempted in order, the next only after the previous PTX is rejected, and the first accepted PTX is used

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| nvrtc-sel-02 | DONE | `src/nvrtc_compat/mod.rs` | `src/nvrtc_compat/pin_policy_tests.rs`, `src/nvrtc_compat/mod.rs` (failing-pin refusal asserted directly; accepted-pinned-PTX consumption is ordering-only in `mod.rs` tests) |

