#!/usr/bin/env bash
# Proof Python uses gguf==0.19.0 and numpy==2.2.6.
# Supply retained or generated layer-18 and layer-19 proof bundles.
set -euo pipefail
if [[ $# -lt 3 || $# -gt 4 ]]; then
    printf 'Usage: %s coda18-proof coda19-proof output-directory [retained-coda20-proof]\n' "$0" >&2
    exit 2
fi
entry=$(realpath -- "$1")
prior=$(realpath -- "$2")
mkdir -p -- "$3"
output=$(realpath -- "$3")
if [[ "$output" == "$entry" || "$output" == "$prior" || -n "$(find "$output" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
    printf 'Output must be distinct from both inputs and new or empty\n' >&2
    exit 2
fi
replay=()
if [[ $# == 4 ]]; then
    held=$(realpath -- "$4")
    [[ "$held" != "$output" ]] || { printf 'Output must differ from retained coda proof\n' >&2; exit 2; }
    replay=(--retained "$held")
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-coda20-oracle.py "$prior" "$output" "${replay[@]}"
RUSTILIO_INK2_CODA18_PROOF="$entry" RUSTILIO_INK2_CODA19_PROOF="$prior" RUSTILIO_INK2_CODA20_PROOF="$output" cargo test --release --locked --features gguf --test inkling2_coda20 -- --ignored --nocapture
