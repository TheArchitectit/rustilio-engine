# Traceability

- Messages subset: the Anthropic route in `src/local_chat_api/anthropic.rs` and `scripts/check-qwen36-local-anthropic.sh`.
- Controlled fixture cases: `tests/local_chat_api.rs` `anthropic_text_json_and_pure_count_use_the_same_typed_input`, `anthropic_rejects_unsupported_input_with_its_error_envelope`, `anthropic_named_sse_is_live_and_never_finishes_after_an_error` and `anthropic_detected_tcp_reset_cannot_complete` cover stop mapping, count isolation, SSE and error/reset boundaries; their answer text is fixture output.
- Released-SDK cases: `tests/local_chat_api.rs` `official_anthropic_sdk_reads_messages_count_and_failures` with `tests/sdk/anthropic_messages.py` and `tests/sdk/requirements-anthropic.txt` cover count and failure handling.
- Real packed-model calls: `tests/gguf.rs` `qwen36_generation::official_anthropic_sdk_counts_and_reads_real_qwen_json` and `official_anthropic_sdk_counts_and_reads_real_qwen_sse`, driven by the gate script.
- Doc: `docs/qwen36-local-anthropic.md`. Broad Claude Code or remote-service compatibility is not claimed.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Local plain-text Anthropic Messages | [01-local-plain-text.md](sprints/01-local-plain-text.md) | Anthropic route in `src/local_chat_api/anthropic.rs`; `tests/local_chat_api.rs` fixture cases and `tests/sdk/anthropic_messages.py`; real packed-model cases in `tests/gguf.rs` driven by `scripts/check-qwen36-local-anthropic.sh` | fixture answer text is not a success claim; the pinned SDK/default-version statement is unverified offline; broad Claude Code or remote-service compatibility is not claimed |
