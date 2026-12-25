#!/usr/bin/env bash
# Exercise the exact CPU answer-only case over a local HTTP socket.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" != 1 ]]; then printf 'usage: %s [existing chat feedback evidence folder]\n' "$0" >&2; exit 2; fi
export RUSTILIO_Q36_CHAT_PROOF=$(cd -- "$1" && pwd -P)
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
p=${PYTHON:-python3}
"$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-chat-oracle.py "$RUSTILIO_Q36_CHAT_PROOF"
"$p" scripts/qwen36-chat-prefill-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-chat-continuation-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
for through in 10 20 30 40; do
    "$p" scripts/qwen36-answer-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --through "$through"
done
"$p" scripts/qwen36-answer-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
cargo test --locked --features local-chat-api --test local_chat_api
for case in real_answer_only_chat_over_loopback_http real_answer_only_matches_independent_vocabulary; do
    cargo test --release --locked --features local-chat-api --test gguf "qwen36_generation::$case" -- --exact --ignored --nocapture
done
