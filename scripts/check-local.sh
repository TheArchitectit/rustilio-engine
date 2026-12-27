#!/usr/bin/env bash
# Deterministic local gate; this does not report hardware acceptance.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
python3 -B scripts/check-openspec-sync.py --repo .
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo build --locked --release --all-features
for fixture in bigram residual contextual; do
  cargo run --locked -- run cpu "$fixture"
done
