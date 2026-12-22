#!/usr/bin/env bash
# Opt-in real-pack slice from exact public ranges; no full checkpoint download.
set -euo pipefail
if [[ "$#" != 0 ]]; then printf 'usage: %s\n' "$0" >&2; exit 2; fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export RUSTILIO_INK2_PROOF="$d/evidence"
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
"${PYTHON:-python3}" scripts/inkling2-gguf-oracle.py "$RUSTILIO_INK2_PROOF"
cargo test --release --locked --features gguf --test inkling2 -- --include-ignored --nocapture
