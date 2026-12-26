# Traceability

**Adoption state:** Phase 1. This capability now uses `<!-- id: -->` requirement
markers and `// spec:` source markers; the rest of the tree remains heading-only.
`openspec/gate-config.json` exists and stays **advisory**.

Run at the head you hand off, on a checkout with a physical `.devgate/` at the
repository root (it is never tracked); the committed `.guardrails/` scope and
dispositions are already present.

```sh
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
```

The tool computes coverage, so this file quotes no fixed covered/13 total. Its
committed marker semantics are: a `// spec:` marker on a named test counts as
execution coverage, and a requirement without one carries a disposition. A test
marker therefore counts as execution even when no live run exists; a marker is
not added for behavior with no test behind it.

The three lane requirements without an executable test are `NOT_RUN` dispositions
in `.guardrails/spec-dispositions.json`, each carrying owner `rustilio
maintainers`, expiry `2027-01-25` and status `open-gate-debt` (recorded
2026-12-25; owner and expiry settled by the owner on 2026-12-26 — `drv-lane-01`
and `drv-lane-03` under D-4, the hardware `NOT_RUN` rows, and `drv-lane-05`
under D-8, the non-hardware gate-debt settlement; D-5 settles lane promotion,
not owner or expiry; all recorded in `sprint-plan.md`). The former
`BLOCKED: architect input (see evidence-governance-addenda)` marker on these
rows is void as a decision gate: this is an AI-driven project and the owner
settles owner decisions. Because the cell is still unprovisioned, no acceptance
is claimed. `drv-lane-07` is marker-covered by
`tests/test_nvdriver_sync.py` (`# spec: drv-lane-07` markers over a changing
offline suite), so it needs no disposition. That suite changes, so no fixed test
count is quoted; enumerate and run it with
`python3 -B -m unittest discover -s tests -p 'test_nvdriver*.py'`. That coverage
is offline software EXERCISED only: this change's committed evidence records no
live PASS for the live refresh and `--expect` handoff, so the row is not
described as fully covered. That live run is a trace note under the software
provenance maintainer role in Sprint 00, not a gate row and not a pass.

All fixed nvdriver and base SHAs in this package are historical records, not
pins: the source identity is refreshed and `--expect`-verified per task
(`drv-lane-07`). The engine revision is static for this package: integrated
`6c90caa1d2140725a9cfecef1ae25d03c288249f`, diff base `6c90caa`. The nvdriver
run-start identity is recorded separately in evidence and never folded into the
static engine base.

Evidence-state labels, aligned with the closure tables in
`specs/cuda-driver-selection/spec.md` and `specs/nvdriver-ci-lane/spec.md`
(re-aligned 2026-12-26): `EXERCISED` = the named tests run and assert the
requirement's scenarios (closure `DONE`); `WIRED` = implementation and related
tests exist but the requirement's scenarios are unasserted (closure `PARTIAL`
or `NOT_RUN`); `NOT_RUN` = no evidence for the requirement. Where a closure cell
is `PARTIAL`, the label names the exercised surface and the uncovered remainder.
A `PARTIAL` row is never labelled `EXERCISED` (re-reconciled after the
2026-12-26 post-commit audit of `f84ac4d`). D-REV-2 carve-out (added after the
2026-12-26 post-commit audit of `9b3367c`): injected-source test doubles are
admissible evidence only for fail-closed/negative behavior, so a requirement
whose evidence class is an observed fact stays `NOT_RUN` even when doubles and
unit tests exist — they are named as the exercised surface, never as evidence.
"Qualification run" below is the evidence-envelope class defined in
`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`:
one of the three run classes — a qualification run (recorded safety approval,
VFIO-only disposable guest, stock driver); the supervised fixture-parity check
and the supervised driver bring-up window are the other two, narrower, classes
and neither may feed these rows.

| Requirement | Reference | Evidence state |
| --- | --- | --- |
| `drv-sel-01` explicit CUDA fails closed | `src/cuda.rs` library gate; `src/driver.rs` enforcement; `tests/driver.rs`; `tests/cli.rs` | WIRED (the policy unit tests run in the offline matrix but assert neither diagnostic scenario — closure `PARTIAL`/`NOT_RUN`; no qualification run of the CUDA-failure path) |
| `drv-sel-02` no CPU substitution | `src/cuda.rs` no-fallback contract; `tests/driver.rs`; `tests/cli.rs` | WIRED (source and policy tests run; the no-visible-device and unsupported-compute-capability scenarios are unasserted — closure `PARTIAL`/`NOT_RUN`; no qualification run) |
| `drv-sel-03` explicit build selection | `src/main.rs` `no_cuda`; `tests/cli.rs` | EXERCISED (CPU-only negative test compiled and green in the default-feature offline cell, `docs/qa/2026-12-26-default-feature-cli-cell.md` — the `--features cuda` matrix never compiles it, so cite that cell and not the matrix — closure `DONE`) |
| `drv-sel-04` observed probe facts | `src/driver.rs` `classify`/`detect`; `tests/driver.rs` | NOT_RUN (no qualification-run observed-facts proof; under the D-REV-2 carve-out the injected-source doubles and their unit tests are the exercised surface only — admissible for fail-closed behavior, never as an observed fact — and the 2026-12-24 host negative is out-of-envelope history, not evidence) |
| `drv-sel-05` selection failure ≠ parity failure | `src/cuda.rs`; `src/main.rs` `check_cuda` | WIRED (probe error precedes `CUDA parity PASS` in code; the probe-failure scenario is unasserted — closure `PARTIAL`/`NOT_RUN`; no qualification run) |
| `drv-sel-06` no host mutation | `src/driver.rs` (reads only); `tests/driver_lane_policy.rs` | WIRED (the workflows/scripts scan is exercised under `drv-lane-02`; no test drives a selection, probe or failure path — closure `PARTIAL`/`NOT_RUN`) |
| `drv-lane-01` pre-provisioned host assertion | `04-ci-runner-infra.md`; `sprint-plan.md` | NOT_RUN (disposition; owner `rustilio maintainers`, expiry `2027-01-25` (D-4, settled 2026-12-26); no `gpu-nvdriver` host) |
| `drv-lane-02` never install/load a driver | `tests/driver_lane_policy.rs`; `PREVENT-DRV-003` | WIRED (policy test over `.github/workflows/` and `scripts/` runs green; the lane-template surface and the missing-prerequisite `NOT_RUN` scenario are uncovered — closure `PARTIAL`) |
| `drv-lane-03` evidence states what executed | `04-ci-runner-infra.md` Sec.7.6; `sprints/05-first-green-and-evidence.md` | NOT_RUN (disposition; owner `rustilio maintainers`, expiry `2027-01-25` (D-4, settled 2026-12-26); no lane run) |
| `drv-lane-04` support claims name the cell | `tests/driver_lane_policy.rs` docs check; research index | WIRED (the top-level docs check — five claim phrases over `README.md` and `docs/architecture.md` (`docs/ci.md` skipped where absent), gated by a same-line `not_run`/`pending`/`unverified`/`not yet` qualifier — runs green in the offline matrix, but it never asserts the scenario: that a support statement names the tested driver version/device/model path, or carries a `BEHAVIOR-PENDING`/`NOT_RUN` label with an owner; prose review covers the rest — closure `PARTIAL`) |
| `drv-lane-05` promotion is recorded | `tasks.md` 6.1; `sprints/06-promotion-and-archive.md` | NOT_RUN (disposition; owner `rustilio maintainers`, expiry `2027-01-25`; D-8 settled 2026-12-26 as open-gate-debt, while D-5 settles the promotion rule itself — promote to blocking only on a recorded first green run on the provisioned host) |
| `drv-lane-06` no credentials/keys/firmware | `PREVENT-DRV-004`; `tests/driver_lane_policy.rs` | WIRED (the test asserts only that the PREVENT-DRV-001..004 strings exist; no test exercises a scanner disposition — the rule, exact path and reason with no rule disabled — so the requirement's only scenario is unasserted — closure `PARTIAL`) |
| `drv-lane-07` current upstream identity every task | `scripts/check-nvdriver.py`; `tests/test_nvdriver_sync.py` (changing suite, run with `python3 -B -m unittest discover -s tests -p 'test_nvdriver*.py'`); `CLAUDE.md`; `CONTRIBUTING.md`; `tasks.md` 0.1–0.3 | EXERCISED offline (code, docs and the discovered offline suite; no fixed count) — this change's committed evidence records no live PASS for the live refresh/`--expect` handoff (software provenance maintainer, Sprint 00) |
| Hardware parity (both drivers) | Research index Sec.falsifiable experiment; Sprint 02/03 | NOT_RUN — owner `rustilio maintainers`, expiry `2027-01-25` (D-4, settled 2026-12-26); no two-driver parity qualification run exists (no pre-provisioned nvdriver cell; the alternate-driver contract approval for the module load is absent and is the one reservation the owner does not self-grant) |

The engine has never executed its own Pascal path on any driver. The recorded
offline CUDA evidence is Ada (`compute_89`) compilation. A separate 2026-12-24
device-parity record at `docs/qa/2026-12-24-cuda-device-parity.md` documents a
real Ada device run, but it was performed on a bare-metal host outside the
project's device envelope: it is out-of-envelope history, supports no claim, and
is not evidence for any row above. No qualification run exists, so no cell
above is hardware-verified; the supervised stock-lane fixture-parity window and
the supervised nvdriver driver bring-up window recorded in `docs/BENCH.md` are
the two narrower device classes and are not evidence for
any row above. Sprints 02–06 exist to turn the `NOT_RUN` rows into
evidence or a recorded boundary.
