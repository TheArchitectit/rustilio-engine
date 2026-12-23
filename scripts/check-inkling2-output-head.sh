#!/usr/bin/env bash
# Verify the independently evaluated sampled output head, without running a model session.
set -euo pipefail
if [[ $# -lt 2 || $# -gt 3 ]]; then
    printf 'Usage: %s prior-proof-directory output-directory [retained-range-directory]\n' "$0" >&2
    exit 2
fi
inputs=$(realpath -- "$1")
mkdir -p -- "$2"
output=$(realpath -- "$2")
replay=()
if [[ $# == 3 ]]; then replay=(--retained-ranges "$(realpath -- "$3")"); fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-output-head-oracle.py "$inputs" "$output" "${replay[@]}"
RUSTILIO_INK2_OUTPUT_HEAD_PROOF="$output" cargo test --locked --features gguf --test inkling2_output_head -- --ignored --nocapture
