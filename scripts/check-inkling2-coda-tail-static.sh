#!/usr/bin/env bash
# Proof Python: gguf==0.19.0 and numpy==2.2.6.
set -euo pipefail
if [[ $# -lt 4 || $# -gt 5 ]]; then
    printf 'Usage: %s coda18-proof coda19-proof coda20-proof output-directory [retained-root]\n' "$0" >&2
    exit 2
fi
entry=$(realpath -- "$1")
first=$(realpath -- "$2")
prior=$(realpath -- "$3")
mkdir -p -- "$4"
output=$(realpath -- "$4")
if [[ "$output" == "$entry" || "$output" == "$first" || "$output" == "$prior" || -n "$(find "$output" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
    printf 'Output must be distinct from all inputs and new or empty\n' >&2
    exit 2
fi
replay21=() replay22=()
if [[ $# == 5 ]]; then
    held=$(realpath -- "$5")
    [[ "$held" != "$output" ]] || { printf 'Output must differ from retained coda proof root\n' >&2; exit 2; }
    replay21=(--retained "$held/layer21")
    replay22=(--retained "$held/layer22")
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-coda-tail-static-oracle.py 21 "$prior" "$output/layer21" "${replay21[@]}"
"${PYTHON:-python3}" scripts/inkling2-coda-tail-static-oracle.py 22 "$output/layer21" "$output/layer22" "${replay22[@]}"
RUSTILIO_INK2_CODA18_PROOF="$entry" RUSTILIO_INK2_CODA19_PROOF="$first" RUSTILIO_INK2_CODA20_PROOF="$prior" RUSTILIO_INK2_CODA21_PROOF="$output/layer21" RUSTILIO_INK2_CODA22_PROOF="$output/layer22" cargo test --release --locked --features gguf --test inkling2_coda_tail_static -- --ignored --nocapture
