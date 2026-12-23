#!/usr/bin/env bash
# Check the independently pinned render and token proof without running model weights.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ "$#" -gt 1 ]]; then
    printf 'Usage: %s [proof-directory]\n' "$0" >&2
    exit 2
fi
replay=()
case "${RUSTILIO_INK2_TEXT_CHAT_REPLAY:-0}" in
    0) ;;
    1)
        [[ "$#" == 1 ]] || { printf 'Replay requires a proof directory\n' >&2; exit 2; }
        replay=(--replay)
        ;;
    *) printf 'Invalid RUSTILIO_INK2_TEXT_CHAT_REPLAY\n' >&2; exit 2 ;;
esac
if [[ "$#" == 1 ]]; then
    mkdir -p -- "$1"
    output=$(cd -- "$1" && pwd -P)
else
    output=$(mktemp -d)
    trap 'rm -rf -- "$output"' EXIT
fi
export PYTHONDONTWRITEBYTECODE=1 OPENBLAS_NUM_THREADS=${OPENBLAS_NUM_THREADS:-2}
rm -f -- "$output/text-chat-oracle.json"
RUSTILIO_INK2_TOKENIZER_REPLAY=${RUSTILIO_INK2_TEXT_CHAT_REPLAY:-0} bash scripts/check-inkling2-tokenizer.sh "$output/tokenizer"
"${PYTHON:-python3}" scripts/inkling2-text-chat-oracle.py "$output/tokenizer" "$output/strata" "$output/text-chat-oracle.json" "${replay[@]}"
export RUSTILIO_INK2_TEXT_CHAT_TOKENIZER="$output/tokenizer/tokenizer.json"
export RUSTILIO_INK2_TEXT_CHAT_ORACLE="$output/text-chat-oracle.json"
cargo test --locked --features gguf,inkling2-tokenizer --test inkling2_text_chat -- --include-ignored --nocapture
