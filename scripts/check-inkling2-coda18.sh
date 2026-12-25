#!/usr/bin/env bash
# Reproduce one isolated packed coda-entry visit over a short controlled causal sequence.
set -euo pipefail
if [[ $# -lt 2 || $# -gt 3 ]]; then
    printf 'Usage: %s prior-proof-directory output-directory [retained-coda-proof-directory]\n' "$0" >&2
    exit 2
fi
prior=$(realpath -- "$1")
mkdir -p -- "$2"
output=$(realpath -- "$2")
if [[ -n "$(find "$output" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
    printf 'Output must be a new or empty directory\n' >&2
    exit 2
fi
replay=()
if [[ $# == 3 ]]; then
    held=$(realpath -- "$3")
    [[ "$held" != "$output" ]] || { printf 'Output must differ from retained coda proof\n' >&2; exit 2; }
    replay=(--retained "$held")
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-coda18-oracle.py "$prior" "$output" "${replay[@]}"
RUSTILIO_INK2_CODA18_PROOF="$output" cargo test --release --locked --features gguf --test inkling2_coda18 -- --ignored --nocapture
