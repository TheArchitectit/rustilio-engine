#!/usr/bin/env bash
# Real GGUF, four complete CPU decoder blocks, independent pinned range oracle.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_Q36_STACK_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
"${PYTHON:-python3}" scripts/qwen36-stack-oracle.py "$RUSTILIO_Q36_STACK_PROOF"
# Use separate test processes so each memory high-water mark describes only its own mode.
cargo test --release --locked --features gguf --test gguf real_qwen36_four_block_stack_matches_independent_oracle -- --exact --ignored --nocapture
cargo test --release --locked --features gguf --test gguf real_qwen36_four_block_stack_file_backed_matches_independent_oracle -- --exact --ignored --nocapture
