#!/usr/bin/env bash
# Exact public checkpoint ranges only; no whole file is fetched or executed.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_INK2_SWA_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2} PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-swa-oracle.py "$RUSTILIO_INK2_SWA_PROOF"
cargo test --release --locked --features gguf --test inkling2_swa -- --include-ignored --nocapture
