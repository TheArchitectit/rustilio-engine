# Sprint 01 — research and wiring (DONE)

**Goal:** turn the alternate-driver question into reviewable material and a
fail-closed code seam. The integration tip `6c90caa` carries the tracked gate
inputs (`.guardrails/scope.json`, `openspec/gate-config.json`,
`.guardrails/spec-dispositions.json`); a physical `.devgate/` at the repository
root is the optional untracked tool that runs the DevGate scripts. The overlay
rules and the disposition ledger are live in the integration.
**Owner:** engine writer + independent auditor.
**State:** done (initial commit `828b9cd`; the ID adoption and planning follow-up
are later commits). The checked items in `tasks.md` record the historical
Sprint 01 gate at its recorded head; they are a prior-gate record, not a claim
that the current head is green. The static engine base is
`6c90caa1d2140725a9cfecef1ae25d03c288249f` (diff base `6c90caa`); the nvdriver
run-start SHA is refreshed and recorded separately, never taken from this base.

## Artifacts

- `docs/research/alternate-driver-support/` — five documents plus the synthesis
  (52,467 words; each ≥8,000).
- `src/driver.rs` — pure `classify`, injected `ProbeSources`, `parse_policy`,
  `detect`, `enforce`, `resolve_from`; `Error::Driver`.
- `src/cuda.rs` — probe after the library gate, before `CudaContext::new`;
  `driver=` in the description.
- `src/main.rs` — `drv-sel-03` marker on the CPU-only rejection.
- `tests/driver.rs` (16 tests), `tests/driver_lane_policy.rs` (4 tests).
- `.guardrails/prevention-rules/pattern-rules.json` — `PREVENT-DRV-001..004`
  (live in the integration overlay; `tests/driver_lane_policy.rs` also checks
  its presence).
- `specs/` — two capability deltas with requirement IDs; `.guardrails/
  spec-dispositions.json`; `openspec/gate-config.json` (advisory). The
  disposition ledger is tracked and live in the integration.
- `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled` — manual-only,
  `gpu-nvdriver` label, not installed.
- `ops/ci/nvdriver-lane/` — image template, operator README, validated
  `infra-info.patch` (not applied; held in the local `infra-info/` drop, not
  tracked - D-REV-1).

## Verification (re-run; do not trust this list)

Rust re-runs are measured green on the current 1.101.0 toolchain (2026-12-26, `docs/qa/2026-12-26-stable-1101-matrix.md`: default 44/0/0, all-features 174 passed / 0 failed / 108 ignored, both clippy forms plus the strict no-exception form clean, fmt clean, release build green; the recorded 1.100.1 matrix is also green); the OpenSpec
CLI is present:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop
openspec validate --all --strict          # 63/63 at the current head (53/53 when recorded; corrected 2026-12-26)
git -C <infra-info-checkout> apply --check <drop>/ops/ci/nvdriver-lane/infra-info.patch
```

DevGate-only: the commands below run with a physical `.devgate/` at the
repository root (optional, untracked). The integration tip tracks the gate
inputs (`.guardrails/scope.json`, `openspec/gate-config.json`,
`.guardrails/spec-dispositions.json`); a missing `secret-allowlist.json` is not a
prerequisite. The diff base is `6c90caa`; `--all` differs in semantics from the
diff gate (old `915/900` pre-existing), and this head has 8 unresolved scanner
findings, so these gates are not green. If no physical `.devgate/` is present,
record each as `NOT_RUN` with that blocker.

```sh
node .devgate/scripts/guardrails-scan.mjs                              # 8 unresolved at this head
python3 .devgate/scripts/regression_check.py --all --fail-if-empty
bash .devgate/scripts/secret-scan.sh --repo . --all
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
# expect: 3 dispositioned, 0 unhandled (drv-lane-07 is marker-covered; the tool computes the covered total)
```

## What this sprint does not prove

No GPU execution, no nvdriver support, no provisioned lane. Hardware parity is
`NOT_RUN`. Do not restate this sprint as evidence of anything else.

## Handoff to Sprint 02

The engine side is frozen. The next sprint needs an approved Pascal host and
must not change `src/driver.rs` or the specs. If 02 exposes a probe defect,
open a separate change; do not weaken the fail-closed contract in place.
