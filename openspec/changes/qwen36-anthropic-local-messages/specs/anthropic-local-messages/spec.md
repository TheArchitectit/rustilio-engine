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
| qwen36-anthropic-local-messages-01 | PARTIAL | `src/local_chat_api/anthropic.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
