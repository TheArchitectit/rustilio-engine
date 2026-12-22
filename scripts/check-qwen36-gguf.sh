#!/usr/bin/env bash
# Opt-in real-pack slice, public exact ranges, no full checkpoint download.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_Q36_GGUF_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
"${PYTHON:-python3}" scripts/qwen36-gguf-oracle.py "$RUSTILIO_Q36_GGUF_PROOF"
cargo test --release --locked --features gguf --test gguf -- --include-ignored --skip real_qwen36_stateful_mixers --skip real_qwen36_complete_first_block --skip real_qwen36_four_block_stack --skip real_qwen36_full_base_decoder --skip real_qwen36_language_head --nocapture
