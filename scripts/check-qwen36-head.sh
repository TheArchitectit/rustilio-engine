#!/usr/bin/env bash
# Two real tokenizer prefix positions, all 40 base layers and the full vocabulary.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_Q36_HEAD_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
for through in 8 16 24 32 40; do
    "${PYTHON:-python3}" scripts/qwen36-base-oracle.py "$RUSTILIO_Q36_HEAD_PROOF" --through "$through"
done
"${PYTHON:-python3}" scripts/qwen36-base-oracle.py "$RUSTILIO_Q36_HEAD_PROOF" --audit-ranges
"${PYTHON:-python3}" scripts/qwen36-head-oracle.py "$RUSTILIO_Q36_HEAD_PROOF"
cargo test --release --locked --features qwen36-tokenizer --test gguf real_qwen36_language_head_matches_independent_vocabulary -- --exact --ignored --nocapture
