#!/usr/bin/env bash
# Verify the answer-only continuation with exact compact evidence and live TCP.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" != 1 ]]; then printf 'usage: %s [existing local answer evidence folder]\n' "$0" >&2; exit 2; fi
export RUSTILIO_Q36_CHAT_PROOF=$(cd -- "$1" && pwd -P)
export OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2} RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
p=${PYTHON:-python3}
"$p" scripts/qwen36-greedy-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-chat-oracle.py "$RUSTILIO_Q36_CHAT_PROOF"
"$p" scripts/qwen36-chat-prefill-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-chat-continuation-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
"$p" scripts/qwen36-answer-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --audit
for through in 10 20 30 40; do
    "$p" scripts/qwen36-answer-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --feedback --through "$through"
done
"$p" scripts/qwen36-answer-oracle.py "$RUSTILIO_Q36_CHAT_PROOF" --feedback --audit
cargo test --locked --features local-chat-api --lib local_chat_api::tests
cargo test --locked --features local-chat-api --test local_chat_api
for case in real_live_answer_stream_over_loopback_sse real_answer_stream_matches_two_independent_vocabularies; do
    cargo test --release --locked --features local-chat-api --test gguf "qwen36_generation::$case" -- --exact --ignored --nocapture
done
