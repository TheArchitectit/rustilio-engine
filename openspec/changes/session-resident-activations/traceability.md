# QA trace and risks

| Requirement | Evidence to run | Failure risk |
| --- | --- | --- |
| Validate full layout | `tests/pipeline.rs` rejects empty, pointwise-first, width mismatch and invalid skip | Wrong strides or out-of-bounds device reads |
| Workspace ownership and reuse | `tests/pipeline.rs`, `tests/resident.rs`, device A/B/A check in `check-cuda` | Buffer aliasing, stale tail rows, input skip source overwritten |
| Preserve behavior | `tests/cli.rs`, `tests/runtime.rs`, `tests/sessions.rs`, 257-wide independent outputs and fixture parity in `check-cuda` | Context regression, math drift, hidden CPU fallback |
| Distinguish gates | `scripts/check-local.sh`, `compile-ptx`, NVIDIA `ptxas`, `check-cuda` on the target | Green development gates mistaken for hardware proof |

AI review checks requirements against the code and test outputs, inspects launch shape and ownership invariants, and blocks handoff for mismatches. RedEye does not have a source/hardware review integration in this repository; a RedEye extension would need to ingest pinned source, run receipts and hardware metadata and validate this trace. The executable local gate is used directly; no central DevGate/RedEye execution is presumed. No human code-review gate is required. Access to an approved compatible NVIDIA host is the hardware blocker if no local device is visible.
