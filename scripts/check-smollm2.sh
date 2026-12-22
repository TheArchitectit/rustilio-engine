#!/usr/bin/env bash
# Deliberately opt-in. Requires genuine pinned assets and the independent Python reference stack.
set -euo pipefail
if [[ "$#" != 1 ]]; then printf 'usage: %s /path/to/pinned-checkpoint\n' "$0" >&2; exit 2; fi
checkpoint=$(cd -- "$1" && pwd -P)
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_SMOLLM2_DIR="$checkpoint" RUSTILIO_SMOLLM2_ORACLE="$d/oracle.json"
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-4} HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
"${PYTHON:-python3}" scripts/smollm2-oracle.py "$checkpoint" "$RUSTILIO_SMOLLM2_ORACLE"
cargo test --release --locked --features smollm2 --test smollm2 -- --include-ignored --nocapture
cargo run --release --locked --features smollm2 -- text cpu "$checkpoint" 'The capital of France is' 6 > "$d/output"
printf ' Paris. Paris is the largest\n' | cmp - "$d/output"
