#!/usr/bin/env bash
# Proof Python uses gguf==0.19.0 and numpy==2.2.6.
set -euo pipefail
if [[ $# != 4 ]]; then
    printf 'Usage: %s coda-proof-root sampled-head-proof full-head-proof new-output-directory\n' "$0" >&2
    exit 2
fi
coda=$(realpath -- "$1")
sample=$(realpath -- "$2")
full=$(realpath -- "$3")
output=$(realpath -m -- "$4")
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-coda-head-oracle.py "$coda/layer23" "$sample" "$full" "$output"
RUSTILIO_INK2_CODA18_PROOF="$coda/layer18" RUSTILIO_INK2_CODA19_PROOF="$coda/layer19" RUSTILIO_INK2_CODA20_PROOF="$coda/layer20" RUSTILIO_INK2_CODA21_PROOF="$coda/layer21" RUSTILIO_INK2_CODA22_PROOF="$coda/layer22" RUSTILIO_INK2_CODA23_PROOF="$coda/layer23" RUSTILIO_INK2_OUTPUT_HEAD_PROOF="$sample" RUSTILIO_INK2_FULL_HEAD_PROOF="$full" RUSTILIO_INK2_CODA_HEAD_PROOF="$output" cargo test --release --locked --features gguf --test inkling2_coda_head_link -- --ignored --nocapture
