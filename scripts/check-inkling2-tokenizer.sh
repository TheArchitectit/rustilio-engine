#!/usr/bin/env bash
# Verify public artifacts against the independent pinned Strata implementation and the Rust codec.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" -gt 1 ]]; then
    printf 'Usage: %s [proof-directory]\n' "$0" >&2; exit 2
fi
if [[ "$#" == 1 ]]; then
    mkdir -p -- "$1"
    export RUSTILIO_INK2_TOKENIZER_PROOF
    RUSTILIO_INK2_TOKENIZER_PROOF=$(cd -- "$1" && pwd -P)
else
    RUSTILIO_INK2_TOKENIZER_PROOF=$(mktemp -d)
    export RUSTILIO_INK2_TOKENIZER_PROOF
    trap 'rm -rf -- "$RUSTILIO_INK2_TOKENIZER_PROOF"' EXIT
fi
replay=()
case "${RUSTILIO_INK2_TOKENIZER_REPLAY:-0}" in
    0) ;;
    1) [[ "$#" == 1 ]] || { printf 'Replay requires a retained proof directory\n' >&2; exit 2; }; replay=(--replay) ;;
    *) printf 'RUSTILIO_INK2_TOKENIZER_REPLAY must be 0 or 1\n' >&2; exit 2 ;;
esac
export PYTHONDONTWRITEBYTECODE=1 OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2}
"${PYTHON:-python3}" scripts/inkling2-tokenizer-oracle.py "$RUSTILIO_INK2_TOKENIZER_PROOF" "${replay[@]}"
# Include the normal fail-closed test and the explicitly opt-in real tokenizer case.
cargo test --locked --features gguf,inkling2-tokenizer --test inkling2_tokenizer -- --include-ignored --nocapture
