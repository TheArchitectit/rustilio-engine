#!/usr/bin/env bash
# Run pinned local Anthropic Messages client and model gates.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ $# != 1 ]]; then printf 'usage: %s [exact local answer evidence folder]\n' "$0" >&2; exit 2; fi
: "${RUSTILIO_ANTHROPIC_PYTHON:?path to the Python executable with the pinned Anthropic SDK}"
export RUSTILIO_Q36_CHAT_PROOF=$(cd -- "$1" && pwd -P)
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
cargo test --locked --features local-chat-api --test local_chat_api anthropic_
cargo test --locked --features local-chat-api --test local_chat_api official_anthropic_sdk_reads_messages_count_and_failures -- --exact --ignored --nocapture
for case in official_anthropic_sdk_counts_and_reads_real_qwen_json official_anthropic_sdk_counts_and_reads_real_qwen_sse; do
    cargo test --release --locked --features local-chat-api --test gguf "qwen36_generation::$case" -- --exact --ignored --nocapture
done
