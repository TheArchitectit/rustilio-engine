## ADDED Requirements

### Requirement: Local plain-text Anthropic Messages
<!-- id: qwen36-anthropic-local-messages-01 -->

The loopback-only model server SHALL serve a bounded Anthropic Messages text subset using the same typed model prompt and greedy runtime as its existing clients.

#### Scenario: Read a bounded text answer and count its prompt
- **WHEN** a supported local client sends text Messages and asks for an answer or a prompt count
- **THEN** it receives the appropriate Anthropic envelope, and the count equals the actual model input without starting inference on the count route

#### Scenario: Complete or fail a live Anthropic stream
- **WHEN** a bounded text stream emits content, finishes, fails, or detects a disconnect
- **THEN** typed SSE events deliver available content live, report a correct finish only on success, and failed local work never becomes an artificial completion

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-anthropic-local-messages-01 | PARTIAL | `src/local_chat_api/anthropic.rs` | `tests/local_chat_api.rs` `anthropic_text_json_and_pure_count_use_the_same_typed_input`, `anthropic_rejects_unsupported_input_with_its_error_envelope`, `anthropic_named_sse_is_live_and_never_finishes_after_an_error`, `anthropic_detected_tcp_reset_cannot_complete` and `official_anthropic_sdk_reads_messages_count_and_failures` - opt-in real-range cases, NOT_RUN in CI |
