#!/usr/bin/env bash
# Reproduce the checked Qwen3.6 text-chat template and first real CPU prediction.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" != 1 ]]; then printf 'usage: %s [existing strict greedy evidence folder]\n' "$0" >&2; exit 2; fi
export RUSTILIO_Q36_CHAT_PROOF=$(cd -- "$1" && pwd -P)
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
p=${PYTHON:-python3}
"$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-chat-oracle.py "$RUSTILIO_Q36_CHAT_PROOF"
for through in 8 16 24 32 40; do
    "$p" scripts/qwen36-chat-prefill-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --through "$through"
done
"$p" scripts/qwen36-chat-prefill-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
for case in real_qwen36_text_chat_matches_packed_jinja qwen36_generation::real_chat_prefill_matches_full_vocabulary qwen36_generation::real_chat_prefix_uses_shared_generation; do
    cargo test --release --locked --features qwen36-tokenizer --test gguf "$case" -- --exact --ignored --nocapture
done
