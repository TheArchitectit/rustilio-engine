#!/usr/bin/env bash
# Real raw-text Qwen3.6 continuation through the shared runtime.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" -gt 1 ]]; then printf 'usage: %s [existing evidence folder]\n' "$0" >&2; exit 2; fi
if [[ "$#" == 1 ]]; then
    export RUSTILIO_Q36_GREEDY_PROOF=$(cd -- "$1" && pwd -P)
else
    d=$(mktemp -d)
    trap 'rm -rf -- "$d"' EXIT
    export RUSTILIO_Q36_GREEDY_PROOF="$d/evidence"
fi
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
p=${PYTHON:-python3}
if [[ ! -f "$RUSTILIO_Q36_GREEDY_PROOF/ranges-compact.json" ]]; then
    for through in 8 16 24 32 40; do
        "$p" scripts/qwen36-base-oracle.py "$RUSTILIO_Q36_GREEDY_PROOF" --through "$through"
    done
    "$p" scripts/qwen36-base-oracle.py "$RUSTILIO_Q36_GREEDY_PROOF" --audit-ranges
    "$p" scripts/qwen36-head-oracle.py "$RUSTILIO_Q36_GREEDY_PROOF"
    "$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_GREEDY_PROOF" --seed-sparse --through 1
fi
for _ in 1 2 3; do
    "$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_GREEDY_PROOF"
done
"$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_GREEDY_PROOF" --audit
for case in uses_shared_loop stops_at_context rolls_back; do
    cargo test --release --locked --features qwen36-tokenizer --test gguf \
        "qwen36_generation::real_qwen36_raw_greedy_$case" -- --exact --ignored --nocapture
done
