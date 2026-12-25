# Traceability

- Clients and fixtures: `tests/sdk/openai_chat.py`, `tests/sdk/openai_chat.cjs` and `tests/sdk/requirements-openai.txt`, driven by `tests/local_chat_api.rs` `official_sdks_read_the_suite_and_raise_on_failures`.
- That fixture suite covers request shapes, both SSE usage layouts, pre-stream errors and failure after partial text for both clients; its content is fixture output, so it establishes error and refusal boundaries only.
- Real packed-model calls: `tests/gguf.rs` `qwen36_generation::official_python_sdk_reads_real_qwen_json` and `official_python_sdk_reads_real_qwen_sse`, driven by `scripts/check-qwen36-local-sdks.sh` over the answer range stores prepared by the JSON model gate.
- JavaScript client: no packed-model case, so its interoperability scenario stays NOT_RUN.
- Doc: `docs/qwen36-local-sdk.md`. Remote connectivity, authentication and unqualified SDK versions remain open.
