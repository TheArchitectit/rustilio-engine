# Sprint 01 — research and wiring (DONE)

**Goal:** turn the alternate-driver question into reviewable material and a
fail-closed code seam. Wiring it into the repository's guardrail and CI surfaces
is a follow-up: those surfaces (`.devgate/`, `.github/workflows/specs.yml`,
`docs/ci.md`, `.guardrails/scope.json`) live on `work/native-gates-and-bench`,
and this branch is based on `origin/main` (e56141429d717fccb29237f02e6ee4af7dcee616), which does not carry them.
The overlay rules and the disposition ledger are staged here and stay inert
until that wiring merges.
**Owner:** engine writer + independent auditor.
**State:** done on branch `research/alternate-driver-support` (rebased initial
commit `591ffd6d96e22e9445182222564050d1f3780385`; the ID adoption and planning follow-up are the later commits
on the same branch).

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
  (staged; no scanner executes it here until the wiring merges, though
  `tests/driver_lane_policy.rs` checks its presence).
- `specs/` — two capability deltas with requirement IDs; `.guardrails/
  spec-dispositions.json`; `openspec/gate-config.json` (advisory). The
  disposition ledger is staged here and inert until the wiring merges.
- `.github/workflows/cuda-nvdriver.yml` — manual-only, `gpu-nvdriver` label.
- `ops/ci/nvdriver-lane/` — image template, operator README, validated
  `infra-info.patch` (not applied).

## Verification (re-run; do not trust this list)

These run on this branch — the Rust toolchain and the OpenSpec CLI are present:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop
/home/build-host/.npm-global/bin/openspec validate --all --strict          # 40/40
git -C /mnt/data/git/infra-info apply --check ops/ci/nvdriver-lane/infra-info.patch
```

Wiring-branch only: the commands below need the wiring `.devgate/` and
`.guardrails/` overlay (`scope.json`, `secret-allowlist.json`), which are absent
here; a bare `.devgate/` without the overlay scans a different tree.
On this branch they are `NOT_RUN` with blocker `wiring .devgate/ and
.guardrails/ overlay absent on a main-based branch`; run them on
`work/native-gates-and-bench` once the wiring merges.

```sh
node .devgate/scripts/guardrails-scan.mjs                              # clean
python3 .devgate/scripts/regression_check.py --all --fail-if-empty     # OK
bash .devgate/scripts/secret-scan.sh --repo . --all                    # OK
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
# expect: 9/12 covered, 3 dispositioned, 0 unhandled
```

## What this sprint does not prove

No GPU execution, no nvdriver support, no provisioned lane. Hardware parity is
`NOT_RUN`. Do not restate this sprint as evidence of anything else.

## Handoff to Sprint 02

The engine side is frozen. The next sprint needs an approved Pascal host and
must not change `src/driver.rs` or the specs. If 02 exposes a probe defect,
open a separate change; do not weaken the fail-closed contract in place.
