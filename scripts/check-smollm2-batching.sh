#!/usr/bin/env bash
# Historical CPU test harness; use only with approved fixtures, inside scripts/rebuild.py.
: "${CARGO_TARGET_DIR:?run through scripts/rebuild.py}"
: "${RUST_COMMIT:?run through scripts/rebuild.py}"
# Deliberately opt-in. Batched SmolLM2 decode against genuine pinned assets and
# the independent Python reference stack: exact per-session IDs first, timing
# and memory reported separately. No network, no GPU, no driver work.
set -euo pipefail
if [[ "$#" != 1 ]]; then printf 'usage: %s /path/to/pinned-checkpoint\n' "$0" >&2; exit 2; fi
checkpoint=$(cd -- "$1" && pwd -P)
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_SMOLLM2_DIR="$checkpoint" RUSTILIO_SMOLLM2_ORACLE="$d/oracle.json"
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-4} HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
export RUSTILIO_SMOLLM2_STEPS=${RUSTILIO_SMOLLM2_STEPS:-6}
"${PYTHON:-python3}" scripts/smollm2-oracle.py "$checkpoint" "$RUSTILIO_SMOLLM2_ORACLE"
for batch in 1 2 4 8 16; do
  printf '== batch %s ==\n' "$batch"
  RUSTILIO_SMOLLM2_BATCH="$batch" \
    cargo test --release --locked --features smollm2 --test smollm2_batching \
      -- --ignored --nocapture batched_decode
done
printf '== stop priority ==\n'
cargo test --release --locked --features smollm2 --test smollm2_batching \
  -- --ignored --nocapture batched_stop_priority
