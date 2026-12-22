#!/usr/bin/env bash
# Deterministic local gate; this does not report hardware acceptance.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo build --locked --release --features cuda,smollm2
for fixture in bigram residual contextual; do
  cargo run --locked -- run cpu "$fixture"
done
