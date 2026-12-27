# Traceability

- Loopback JSON route: `src/local_chat_api.rs` and `scripts/check-qwen36-local-api.sh`, with the answer oracle in `scripts/qwen36-answer-oracle.py` over `scripts/qwen36-answer-ranges.tsv`.
- Real answer-only path: opt-in `tests/gguf.rs` cases `qwen36_generation::real_answer_only_chat_over_loopback_http` and `real_answer_only_matches_independent_vocabulary`, driven by the gate script over the checked range stores.
- Controlled fixture cases: `tests/local_chat_api.rs` `loopback_chat_has_structured_stops_usage_and_errors` covers stop mapping, usage and error envelopes; its answer text is fixture output and no success claim rests on it.
- Token-budget rule: the conflicting `max_completion_tokens`/`max_tokens` pair is rejected by the request validation covered in the same route test.
- Incomplete-file refusal before readiness: `tests/local_chat_api.rs` `cli_refuses_a_short_packed_file_before_readiness`.
- Whole-file startup: the documented `serve-qwen36` CLI path is unexercised; acceptance rests on the range-backed harness.
- Local report: `docs/qa/2026-12-22-qwen36-local-api.md`. Real Qwen EOS and full model installation remain open.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Verified local non-streaming chat | [01-local-answer-only-chat.md](sprints/01-local-answer-only-chat.md) | `src/local_chat_api.rs`; `scripts/check-qwen36-local-api.sh`; answer oracle over the checked range stores; opt-in real cases in `tests/gguf.rs` | the documented whole-file `serve-qwen36` CLI path is unexercised; acceptance rests on the range-backed harness |
| Token budget precedence is rejection, not override | [01-local-answer-only-chat.md](sprints/01-local-answer-only-chat.md) | `src/local_chat_api.rs:554-563` rejects a conflicting `max_completion_tokens`/`max_tokens` pair with `400 invalid_token_budget`; `tests/local_chat_api.rs` route test | the Rust test is not re-run at this head and no spec marker cites this id |
| Acceptance is the range-backed harness | [01-local-answer-only-chat.md](sprints/01-local-answer-only-chat.md) | prerequisite record: the range-backed harness and the checked range stores are the acceptance surface | the documented whole-file CLI startup path remains unexercised |
