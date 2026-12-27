# Traceability

- Typed renderer and template identity: `src/qwen36_chat.rs`, `src/qwen36_generate.rs`, `scripts/check-qwen36-chat.sh` and `scripts/qwen36-chat-oracle.py`.
- Rust template gate: `tests/gguf.rs` `real_qwen36_text_chat_matches_packed_jinja`.
- Real chat prefill: `scripts/qwen36-chat-prefill-oracle.py` over the pinned spans in `scripts/qwen36-chat-prefill-ranges.tsv`.
- Tokenizer acceptance: Rust and Python share the upstream Tokenizers implementation, so agreement is wired evidence; an independent tokenizer oracle is required before a PASS.
- Terminator acceptance: the shared-loop stop contract is covered by a controlled fixture; real Qwen EOS emission is not evidence here.
- Local report: `docs/qa/2026-12-22-qwen36-chat.md`.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Pinned Qwen3.6 plain-text chat requests | [01-text-chat-contract.md](sprints/01-text-chat-contract.md) | `src/qwen36_chat.rs`, `src/qwen36_generate.rs`, `scripts/check-qwen36-chat.sh` and the oracle; `tests/gguf.rs` template case | tokenizer agreement is wired evidence (same upstream implementation), not an independent oracle; real EOS is not evidence |
| The chat adapter preserves the raw completion path and rejects malformed input | [01-text-chat-contract.md](sprints/01-text-chat-contract.md) | `tests/gguf.rs` template case and controlled malformed-input cases | independent tokenizer oracle missing; the requirement stays NOT_RUN for a PASS |
| Shared chat termination | [01-text-chat-contract.md](sprints/01-text-chat-contract.md) | shared-loop stop contract covered by a controlled fixture | no accepted run has emitted a real Qwen EOS ID; end-token acceptance is NOT_RUN |
