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
in `.guardrails/spec-dispositions.json`, each carrying the current ledger owner,
expiry and status `open-gate-debt` (recorded 2026-12-25). `drv-lane-01` and
`drv-lane-03` record the marker
`BLOCKED: architect input (see evidence-governance-addenda)` as both owner and
expiry (owner decision D-4); `drv-lane-05` records owner `rustilio maintainers`
with the same `BLOCKED: architect input (see evidence-governance-addenda)` expiry
(owner decision D-5). Because decisions D-4 and D-5 remain open, no acceptance is
claimed. `drv-lane-07` is marker-covered by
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

| Requirement | Reference | Evidence state |
| --- | --- | --- |
| `drv-sel-01` explicit CUDA fails closed | `src/cuda.rs` library gate; `src/driver.rs` enforcement; `tests/driver.rs`; `tests/cli.rs` | WIRED (policy unit tests; no in-envelope CUDA-failure device run) |
| `drv-sel-02` no CPU substitution | `src/cuda.rs` no-fallback contract; `tests/driver.rs`; `tests/cli.rs` | WIRED (source and policy tests; no in-envelope device run) |
| `drv-sel-03` explicit build selection | `src/main.rs` `no_cuda`; `tests/cli.rs` | EXERCISED (CPU-only negative test) |
| `drv-sel-04` observed probe facts | `src/driver.rs` `classify`/`detect`; `tests/driver.rs` | NOT_RUN (no in-envelope observed-facts proof). The injected-source unit tests are unverified test doubles permitted by D-REV-2 only for fail-closed/negative behavior, and the 2026-12-24 host negative is out-of-envelope history, not evidence |
| `drv-sel-05` selection failure ≠ parity failure | `src/cuda.rs`; `src/main.rs` `check_cuda` | WIRED (probe error precedes `CUDA parity PASS`; no in-envelope device run) |
| `drv-sel-06` no host mutation | `src/driver.rs` (reads only); `tests/driver_lane_policy.rs` | EXERCISED (no install/load in workflows or scripts) |
| `drv-lane-01` pre-provisioned host assertion | `04-ci-runner-infra.md`; `sprint-plan.md` | NOT_RUN (disposition; owner and expiry `BLOCKED: architect input (see evidence-governance-addenda)`; no `gpu-nvdriver` host) |
| `drv-lane-02` never install/load a driver | `tests/driver_lane_policy.rs`; `PREVENT-DRV-003` | EXERCISED (policy test over workflows and scripts) |
| `drv-lane-03` evidence states what executed | `04-ci-runner-infra.md` Sec.7.6; `sprints/05-first-green-and-evidence.md` | NOT_RUN (disposition; owner and expiry `BLOCKED: architect input (see evidence-governance-addenda)`; no lane run) |
| `drv-lane-04` support claims name the cell | `tests/driver_lane_policy.rs` docs check; research index | WIRED (narrow top-level docs check; prose review) |
| `drv-lane-05` promotion is recorded | `tasks.md` 6.1; `sprints/06-promotion-and-archive.md` | NOT_RUN (disposition; owner `rustilio maintainers`, expiry `BLOCKED: architect input (see evidence-governance-addenda)`; D-5 promotion undecided) |
| `drv-lane-06` no credentials/keys/firmware | `PREVENT-DRV-004`; `tests/driver_lane_policy.rs` | EXERCISED (scanner + rule-presence test) |
| `drv-lane-07` current upstream identity every task | `scripts/check-nvdriver.py`; `tests/test_nvdriver_sync.py` (changing suite, run with `python3 -B -m unittest discover -s tests -p 'test_nvdriver*.py'`); `CLAUDE.md`; `CONTRIBUTING.md`; `tasks.md` 0.1–0.3 | EXERCISED offline (code, docs and the discovered offline suite; no fixed count) — this change's committed evidence records no live PASS for the live refresh/`--expect` handoff (software provenance maintainer, Sprint 00) |
| `drv-lane-08` every rebuild resolves both live identities | `scripts/rebuild.py`; `tests/test_rebuild.py` (`RebuildWrapper`, `# spec: drv-lane-08` over injected live queries, engine identity and real wrapped processes); `tasks.md` 0.4 | EXERCISED offline (the wrapper's ordering, export, CI-no-install and fail-closed paths; Cargo's own build identity matched to `pkg.cargo.version` and distinct from rustc's; a substituted compiler and a dirty or moved engine checkout refused; post-run checks after a failing child; the live manifest was read once for the parse only; no live nvdriver refresh, rustup update or image build was run: `NOT_RUN`) |
| Hardware parity (both drivers) | Research index Sec.falsifiable experiment; Sprint 02/03 | NOT_RUN — `BLOCKED: architect input (see evidence-governance-addenda)`; no in-envelope two-driver parity run exists (the alternate-driver contract and hardware are unapproved) |

The engine has never executed its own Pascal path on any driver. The recorded
offline CUDA evidence is Ada (`compute_89`) compilation. A separate 2026-12-24
device-parity record at `docs/qa/2026-12-24-cuda-device-parity.md` documents a
real Ada device run, but it was performed on a bare-metal host outside the
project's device envelope: it is out-of-envelope history, supports no claim, and
is not evidence for any row above. No in-envelope device run exists, so no cell
above is hardware-verified. Sprints 02–06 exist to turn the `NOT_RUN` rows into
evidence or a recorded boundary.
