# Traceability

- Loopback JSON route: `src/local_chat_api.rs` and `scripts/check-qwen36-local-api.sh`, with the answer oracle in `scripts/qwen36-answer-oracle.py` over `scripts/qwen36-answer-ranges.tsv`.
- Real answer-only path: opt-in `tests/gguf.rs` cases `qwen36_generation::real_answer_only_chat_over_loopback_http` and `real_answer_only_matches_independent_vocabulary`, driven by the gate script over the checked range stores.
- Controlled fixture cases: `tests/local_chat_api.rs` `loopback_chat_has_structured_stops_usage_and_errors` covers stop mapping, usage and error envelopes; its answer text is fixture output and no success claim rests on it.
- Token-budget rule: the conflicting `max_completion_tokens`/`max_tokens` pair is rejected by the request validation covered in the same route test.
- Incomplete-file refusal before readiness: `tests/local_chat_api.rs` `cli_refuses_a_short_packed_file_before_readiness`.
- Whole-file startup: the documented `serve-qwen36` CLI path is unexercised; acceptance rests on the range-backed harness.
- Local report: `docs/qa/2026-12-22-qwen36-local-api.md`. Real Qwen EOS and full model installation remain open.
