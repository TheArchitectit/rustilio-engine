# Traceability

| Scope | Reference | Evidence state |
| --- | --- | --- |
| `drv-sel-01` explicit CUDA fails closed | `src/cuda.rs` library gate; `src/driver.rs` enforcement; `tests/driver.rs` | WIRED (unit tests exercise the policy; hardware execution NOT_RUN) |
| `drv-sel-02` no CPU substitution | `src/cuda.rs` no-fallback contract; `tests/driver.rs`; `tests/driver_lane_policy.rs` | WIRED (policy test; no source path selects CPU on a CUDA error) |
| `drv-sel-03` explicit build selection | `src/main.rs` `no_cuda`; `tests/cli.rs` | EXERCISED (existing CPU-only negative test) |
| `drv-sel-04` observed probe facts | `src/driver.rs` `classify`/`detect`; `tests/driver.rs` | EXERCISED (14 unit tests, injected sources) |
| `drv-sel-05` selection failure ≠ parity failure | `src/cuda.rs`; `src/main.rs` `check_cuda` | WIRED (probe error precedes `CUDA parity PASS`; no device run) |
| `drv-sel-06` no host mutation | `src/driver.rs` (reads only); `tests/driver_lane_policy.rs` | EXERCISED (no install/load in workflows or scripts) |
| `drv-lane-01` pre-provisioned host assertion | `docs/research/alternate-driver-support/04-ci-runner-infra.md` | DOC-DELIVERABLE (lane not provisioned) |
| `drv-lane-02` never install/load a driver | `tests/driver_lane_policy.rs`; `PREVENT-DRV-003` | EXERCISED (policy test over workflows and scripts) |
| `drv-lane-03` evidence states what executed | `04-ci-runner-infra.md` runbook | DOC-DELIVERABLE |
| `drv-lane-04` support claims name the cell | `tests/driver_lane_policy.rs` docs check; research index | WIRED (narrow top-level docs check; prose review) |
| `drv-lane-05` promotion is recorded | `tasks.md` 5.3; owner decision D-5 | NOT_RUN (no green run yet) |
| `drv-lane-06` no credentials/keys/firmware | `PREVENT-DRV-004`; `tests/driver_lane_policy.rs` | EXERCISED (scanner + rule-presence test) |
| Hardware parity (both drivers) | Research index §falsifiable experiment | BEHAVIOR-PENDING / NOT_RUN — owner TBD (D-4) |

The engine has never executed its own Pascal path on any driver; all recorded
CUDA evidence is offline Ada (`compute_89`) compilation. No cell above is
described as hardware-verified.
