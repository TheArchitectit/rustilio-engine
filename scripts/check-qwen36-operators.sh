#!/usr/bin/env bash
# Real pack operator proof with independent Python oracle, no full weights.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_Q36_OPERATORS_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
"${PYTHON:-python3}" scripts/qwen36-operators-oracle.py "$RUSTILIO_Q36_OPERATORS_PROOF"
cargo test --release --locked --features gguf --test gguf real_qwen36_stateful_mixers -- --ignored --nocapture
