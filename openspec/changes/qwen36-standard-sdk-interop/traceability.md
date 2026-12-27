# Traceability

- Clients and fixtures: `tests/sdk/openai_chat.py`, `tests/sdk/openai_chat.cjs` and `tests/sdk/requirements-openai.txt`, driven by `tests/local_chat_api.rs` `official_sdks_read_the_suite_and_raise_on_failures`.
- That fixture suite covers request shapes, both SSE usage layouts, pre-stream errors and failure after partial text for both clients; its content is fixture output, so it establishes error and refusal boundaries only.
- Real packed-model calls: `tests/gguf.rs` `qwen36_generation::official_python_sdk_reads_real_qwen_json` and `official_python_sdk_reads_real_qwen_sse`, driven by `scripts/check-qwen36-local-sdks.sh` over the answer range stores prepared by the JSON model gate.
- JavaScript client: no packed-model case, so its interoperability scenario stays NOT_RUN.
- Doc: `docs/qwen36-local-sdk.md`. Remote connectivity, authentication and unqualified SDK versions remain open.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Official SDK interoperability on loopback | [01-official-clients.md](sprints/01-official-clients.md) | `tests/sdk/openai_chat.py`, `tests/sdk/openai_chat.cjs` and `tests/sdk/requirements-openai.txt`; `tests/local_chat_api.rs` fixture case; real packed cases via `scripts/check-qwen36-local-sdks.sh` | the JavaScript client has no packed-model case, so its interoperability scenario stays NOT_RUN; remote connectivity, authentication and unqualified SDK versions remain open |
