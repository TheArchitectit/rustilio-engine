#!/usr/bin/env bash
# Deterministic local gate; this does not report hardware acceptance.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ -f scripts/check-openspec-sync.py ]]; then
  sync_rc=0
  python3 -B scripts/check-openspec-sync.py --repo . || sync_rc=$?
  if [[ $sync_rc -ne 0 && $sync_rc -ne 3 ]]; then
    exit "$sync_rc"
  fi
fi
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo build --locked --release --all-features
for fixture in bigram residual contextual; do
  cargo run --locked -- run cpu "$fixture"
done
