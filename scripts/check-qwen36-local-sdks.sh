#!/usr/bin/env bash
# Readiness: pinned SDK dependencies are installed in separate isolated directories.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ $# != 1 ]]; then
    printf 'usage: %s [exact local answer evidence folder]\n' "$0" >&2
    exit 2
fi
: "${RUSTILIO_OPENAI_PYTHON:?path to the Python executable with the pinned OpenAI SDK}"
: "${RUSTILIO_OPENAI_NODE_ROOT:?path to the project directory with the pinned JS OpenAI SDK}"
export RUSTILIO_Q36_CHAT_PROOF=$(cd -- "$1" && pwd -P)
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
cargo test --locked --features local-chat-api --test local_chat_api official_sdks_read_the_suite_and_raise_on_failures -- --exact --ignored --nocapture
for case in official_python_sdk_reads_real_qwen_json official_python_sdk_reads_real_qwen_sse; do
    cargo test --release --locked --features local-chat-api --test gguf "qwen36_generation::$case" -- --exact --ignored --nocapture
done
