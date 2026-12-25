# Traceability

**Adoption state:** Phase 1. This capability now uses `<!-- id: -->` requirement
markers and `// spec:` source markers; the rest of the tree remains heading-only.
`openspec/gate-config.json` exists and stays **advisory**.

Run at the head you hand off:

```sh
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
# expect: 9/12 requirements covered
#         3 dispositioned, 0 unhandled
```

The three lane requirements no test can cover yet are `NOT_RUN` dispositions in
`.guardrails/spec-dispositions.json`, each with an owner and a reason. A marker
on a `NOT_RUN` row is rejected by the gate, so do not add one until the behavior
exists.

| Requirement | Reference | Evidence state |
| --- | --- | --- |
| `drv-sel-01` explicit CUDA fails closed | `src/cuda.rs` library gate; `src/driver.rs` enforcement; `tests/driver.rs`; `tests/cli.rs` | WIRED (policy unit tests; no CUDA-failure hardware run) |
| `drv-sel-02` no CPU substitution | `src/cuda.rs` no-fallback contract; `tests/driver.rs`; `tests/cli.rs` | WIRED (source and policy tests; no device run) |
| `drv-sel-03` explicit build selection | `src/main.rs` `no_cuda`; `tests/cli.rs` | EXERCISED (CPU-only negative test) |
| `drv-sel-04` observed probe facts | `src/driver.rs` `classify`/`detect`; `tests/driver.rs` | EXERCISED (16 unit tests, injected sources) |
| `drv-sel-05` selection failure ≠ parity failure | `src/cuda.rs`; `src/main.rs` `check_cuda` | WIRED (probe error precedes `CUDA parity PASS`; no device run) |
| `drv-sel-06` no host mutation | `src/driver.rs` (reads only); `tests/driver_lane_policy.rs` | EXERCISED (no install/load in workflows or scripts) |
| `drv-lane-01` pre-provisioned host assertion | `04-ci-runner-infra.md`; `sprint-plan.md` | NOT_RUN (disposition; no `gpu-nvdriver` host) |
| `drv-lane-02` never install/load a driver | `tests/driver_lane_policy.rs`; `PREVENT-DRV-003` | EXERCISED (policy test over workflows and scripts) |
| `drv-lane-03` evidence states what executed | `04-ci-runner-infra.md` §7.6; `sprints/05-first-green-and-evidence.md` | NOT_RUN (disposition; no lane run) |
| `drv-lane-04` support claims name the cell | `tests/driver_lane_policy.rs` docs check; research index | WIRED (narrow top-level docs check; prose review) |
| `drv-lane-05` promotion is recorded | `tasks.md` 6.1; `sprints/06-promotion-and-archive.md` | NOT_RUN (disposition; D-5 undecided) |
| `drv-lane-06` no credentials/keys/firmware | `PREVENT-DRV-004`; `tests/driver_lane_policy.rs` | EXERCISED (scanner + rule-presence test) |
| Hardware parity (both drivers) | Research index §falsifiable experiment; Sprint 02/03 | BEHAVIOR-PENDING / NOT_RUN — owner TBD (D-4) |

The engine has never executed its own Pascal path on any driver; all recorded
CUDA evidence is offline Ada (`compute_89`) compilation. No cell above is
described as hardware-verified. Sprints 02–06 exist to turn the `NOT_RUN` rows
into evidence or a recorded boundary.
