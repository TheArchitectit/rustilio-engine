#!/usr/bin/env bash
# Deterministic local gate; this does not report hardware acceptance.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

if [[ $# -eq 0 ]]; then
  python3 -B scripts/check-release.py
elif [[ $# -eq 2 && $1 == "--candidate" ]]; then
  python3 -B scripts/check-release.py --candidate "$2"
else
  echo "usage: $0 [--candidate v0.1.0-alpha.N]" >&2
  exit 2
fi

if [[ -f scripts/check-openspec-sync.py ]]; then
  sync_rc=0
  python3 -B scripts/check-openspec-sync.py --repo . || sync_rc=$?
  if [[ $sync_rc -ne 0 && $sync_rc -ne 3 ]]; then
    exit "$sync_rc"
  fi
fi

python3 -B scripts/slice_ledger.py check

python3 -B tests/gen_floors.py

cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo build --locked --release --all-features
for fixture in bigram residual contextual; do
  cargo run --locked -- run cpu "$fixture"
done

# The same data-driven AIGGP suite the CI gates job runs (gate-wire-01). It
# exits 2 with every gate named NOT_RUN when the untracked framework overlay is
# absent; that is a real local setup failure, not a skip. A topology deny-list
# is read from TOPOLOGY_DENYLIST when the operator supplies one; without it the
# topology-hygiene gate reports NOT_RUN naming the absent list, never green.
DEVGATE_ROOT=.devgate bash scripts/run-aiggp-gates.sh
