## ADDED Requirements

### Requirement: Verified local non-streaming chat
<!-- id: qwen36-local-chat-api-01 -->
The loopback-only adapter SHALL serve an explicitly bounded plain-text subset of POST `/v1/chat/completions` backed by the existing prepared Qwen3.6 CPU runtime and pinned no-thinking template.

#### Scenario: A real answer-only request returns the expected completion
- **WHEN** a local client posts supported chat JSON for the pinned model
- **THEN** HTTP success contains the real independently verified text, model ID, role, usage and correct stop reason in the non-stream completion envelope

#### Scenario: Invalid or unsupported requests fail before model work
- **WHEN** the request is malformed, uses unsupported fields, asks for an unknown model, or has no output room
- **THEN** the response reports an appropriate client error without silently changing the request or generating an answer

#### Scenario: Distinguish stop and inference failure
- **WHEN** the shared runtime stops at a token or context limit, reaches a configured EOS, or returns an inference failure
- **THEN** the adapter preserves the corresponding truthful completion result or raises a stable non-success error without leaking backend details
