#!/usr/bin/env bash
# Start from the strict packed raw and first-chat evidence folders.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" != 1 ]]; then printf 'usage: %s [existing first-chat evidence folder]\n' "$0" >&2; exit 2; fi
export RUSTILIO_Q36_CHAT_PROOF=$(cd -- "$1" && pwd -P)
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
p=${PYTHON:-python3}
"$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-chat-oracle.py "$RUSTILIO_Q36_CHAT_PROOF"
"$p" scripts/qwen36-chat-prefill-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
for _ in 1 2; do
    for through in 10 20 30 40; do
        "$p" scripts/qwen36-chat-continuation-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --through "$through"
    done
done
"$p" scripts/qwen36-chat-continuation-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
for case in real_chat_feedback_shared_loop real_chat_feedback_context_boundary real_chat_feedback_full_logits; do
    cargo test --release --locked --features qwen36-tokenizer --test gguf "qwen36_generation::$case" -- --exact --ignored --nocapture
done
