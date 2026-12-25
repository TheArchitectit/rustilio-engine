#!/usr/bin/env bash
# Real exact ranges from the pinned Inkling pack, no full file fetched.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_INK2_SWA_PROOF="$d/swa" RUSTILIO_INK2_LAYER_PROOF="$d/layer" RUSTILIO_INK2_STATIC_PROOF="$d/static"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2} PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-swa-oracle.py "$RUSTILIO_INK2_SWA_PROOF"
"${PYTHON:-python3}" scripts/inkling2-layer-oracle.py "$RUSTILIO_INK2_LAYER_PROOF" "$RUSTILIO_INK2_SWA_PROOF"
"${PYTHON:-python3}" scripts/inkling2-static-oracle.py "$RUSTILIO_INK2_STATIC_PROOF" "$RUSTILIO_INK2_SWA_PROOF" "$RUSTILIO_INK2_LAYER_PROOF"
cargo test --release --locked --features gguf --test inkling2_static -- --include-ignored --nocapture
