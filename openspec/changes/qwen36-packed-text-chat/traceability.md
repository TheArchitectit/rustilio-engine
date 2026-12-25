# Traceability

- Typed renderer and template identity: `src/qwen36_chat.rs`, `src/qwen36_generate.rs`, `scripts/check-qwen36-chat.sh` and `scripts/qwen36-chat-oracle.py`.
- Rust template gate: `tests/gguf.rs` `real_qwen36_text_chat_matches_packed_jinja`.
- Real chat prefill: `scripts/qwen36-chat-prefill-oracle.py` over the pinned spans in `scripts/qwen36-chat-prefill-ranges.tsv`.
- Tokenizer acceptance: Rust and Python share the upstream Tokenizers implementation, so agreement is wired evidence; an independent tokenizer oracle is required before a PASS.
- Terminator acceptance: the shared-loop stop contract is covered by a controlled fixture; real Qwen EOS emission is not evidence here.
- Local report: `docs/qa/2026-12-22-qwen36-chat.md`.
