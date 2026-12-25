#!/usr/bin/env bash
# Real indexed 40-layer CPU base decoder. Can take several minutes and gigabytes of transfer.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_Q36_BASE_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
for through in 8 16 24 32 40; do
    "${PYTHON:-python3}" scripts/qwen36-base-oracle.py "$RUSTILIO_Q36_BASE_PROOF" --through "$through"
done
"${PYTHON:-python3}" scripts/qwen36-base-oracle.py "$RUSTILIO_Q36_BASE_PROOF" --audit-ranges
cargo test --release --locked --features gguf --test gguf real_qwen36_full_base_decoder_matches_independent_oracle -- --exact --ignored --nocapture
