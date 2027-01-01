#!/usr/bin/env bash
# spec: drv-lane-08, alpha-release-discipline-05
# Deterministic local gate; this does not report hardware acceptance.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

# Commit and push before any check runs: a result measured on local-only
# work cannot be reproduced and the work can be lost with the checkout. This
# gate is first, ahead of the usage and release dispatch, so no check at all
# runs on local-only work.
if [[ -f scripts/check-pushed.py ]]; then
  python3 -B scripts/check-pushed.py
fi

if [[ $# -eq 0 ]]; then
  python3 -B scripts/check-release.py
elif [[ $# -eq 2 && $1 == "--candidate" ]]; then
  python3 -B scripts/check-release.py --candidate "$2"
else
  echo "usage: $0 [--candidate v0.1.0-alpha.N]" >&2
  exit 2
fi

# Gate coverage: every gate the runner can select has an entry, and a gate
# that cannot run names its blocker and owner. A missing tooling checkout is
# NOT_RUN (exit 2), never a pass.
if [[ -f scripts/check-gate-coverage.py ]]; then
  cov_rc=0
  python3 -B scripts/check-gate-coverage.py || cov_rc=$?
  if [[ $cov_rc -ne 0 && $cov_rc -ne 2 ]]; then
    exit "$cov_rc"
  fi
fi

if [[ -f scripts/check-openspec-sync.py ]]; then
  sync_rc=0
  python3 -B scripts/check-openspec-sync.py --repo . || sync_rc=$?
  if [[ $sync_rc -ne 0 && $sync_rc -ne 3 ]]; then
    exit "$sync_rc"
  fi
fi

git fetch --quiet origin +refs/claims/ledger:refs/claims/ledger 2>/dev/null || true
python3 -B scripts/slice_ledger.py check

if [[ -f scripts/check-work-branches.py ]]; then
  branches_rc=0
  python3 -B scripts/check-work-branches.py --repo . || branches_rc=$?
  if [[ $branches_rc -ne 0 && $branches_rc -ne 3 ]]; then
    exit "$branches_rc"
  fi
fi

python3 -B tests/gen_floors.py

# One guarded run (drv-lane-08): rebuild.py refreshes the nvdriver clone and the
# stable toolchain, exports the verified identities and a unique CARGO_TARGET_DIR,
# then runs this whole bash -e sequence and rechecks both ends. The cargo
# commands and the AIGGP build gate stay literal inside the sequence; the suite
# builds too, so it is inside the guarded run and its failure is never green.
python3 -B scripts/rebuild.py -- bash -e -c '
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo build --locked --release --all-features
for fixture in bigram residual contextual; do
  cargo run --locked -- run cpu "$fixture"
done

DEVGATE_ROOT=.devgate bash scripts/run-aiggp-gates.sh
'
