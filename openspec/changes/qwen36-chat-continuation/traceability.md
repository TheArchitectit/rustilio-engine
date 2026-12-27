# Traceability

- Real chat feedback: the shared loop in `src/qwen36_generate.rs` and `scripts/check-qwen36-chat-continuation.sh`.
- Independent continuation and full-vocabulary comparison: `scripts/qwen36-chat-continuation-oracle.py` over the pinned spans in `scripts/qwen36-chat-continuation-ranges.tsv`.
- Shared-loop, context-boundary and full-logit cases: opt-in `tests/gguf.rs` cases `real_chat_feedback_shared_loop`, `real_chat_feedback_context_boundary`, `real_chat_feedback_full_logits` and `real_chat_prefill_matches_full_vocabulary`.
- Numerical acceptance: governed by the tracked tolerance table cited by the capability spec; no approved value currently exists.
- Local report: `docs/qa/2026-12-22-qwen36-chat-continuation.md`. Real Qwen EOS emission is not evidence here, and external review remains open.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Independently verified packed Qwen3.6 chat feedback | [01-real-chat-feedback.md](sprints/01-real-chat-feedback.md) | shared loop `src/qwen36_generate.rs`; `scripts/check-qwen36-chat-continuation.sh` and oracle over pinned spans; opt-in `tests/gguf.rs` cases | no approved tolerance value; real Qwen EOS emission is not evidence here; external review open |
