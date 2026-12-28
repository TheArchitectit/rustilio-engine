#!/usr/bin/env bash
# Historical CPU test harness; use only with approved fixtures, inside scripts/rebuild.py.
: "${CARGO_TARGET_DIR:?run through scripts/rebuild.py}"
: "${RUST_COMMIT:?run through scripts/rebuild.py}"
# Bank-ceiling harness. Measures how coarsely a dense FFN bank may be quantized
# before the down-projection error breaks a declared share of the residual norm.
#
# Opt-in and network-free: the pack must already exist locally. A pack without
# a checkpoint is reported as NOT_RUN with the exact blocker; nothing is
# downloaded and no device, driver or service is touched.
#
# usage: check-bank-ceiling.sh <pack-dir> [prompt-set] [budget]
# exit:  0 pass, 2 measured failure, 3 NOT_RUN (fail closed), 1 harness error
set -euo pipefail

if [[ "$#" -lt 1 || "$#" -gt 3 ]]; then
    printf 'usage: %s <pack-dir> [prompt-set] [budget]\n' "$0" >&2
    exit 64
fi

pack=$1
prompts=${2:-scripts/bank-ceiling-prompts.txt}
budget=${3:-}

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-4}
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1

out=$(cargo run --quiet --release --locked --features smollm2 -- \
    bank-ceiling "$pack" "$prompts" ${budget:+"$budget"})
printf '%s\n' "$out"

status=$(printf '%s' "$out" | grep -o '"status":"[A-Z_]*"' | head -n1 | tr -d '"' | cut -d: -f2 || true)
case "$status" in
    PASS) exit 0 ;;
    FAIL) exit 2 ;;
    NOT_RUN) exit 3 ;;
    *) printf 'harness produced no status\n' >&2; exit 1 ;;
esac
