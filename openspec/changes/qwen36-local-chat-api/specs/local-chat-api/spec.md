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
- **AND** a configured EOS here is the shared-runtime stop contract only; real Qwen EOS emission is not claimed by this scenario

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-01 | PARTIAL | `src/local_chat_api.rs` | `tests/gguf.rs` `real_answer_only_chat_over_loopback_http` and `real_answer_only_matches_independent_vocabulary`, plus `tests/local_chat_api.rs` `loopback_chat_has_structured_stops_usage_and_errors` for the typed envelope - opt-in real-range cases, NOT_RUN in CI |

### Requirement: Token budget precedence is rejection, not override
<!-- id: qwen36-local-chat-api-02 -->

The adapter SHALL accept either `max_completion_tokens` or `max_tokens` for a positive budget that fits the remaining served context, as specified by `qwen36-local-chat-api-05`. If both are present, their values SHALL agree. The adapter SHALL reject conflicting values before inference rather than silently preferring one spelling.

#### Scenario: Conflicting budgets are refused
- **WHEN** a request supplies `max_completion_tokens` and `max_tokens` with different values
- **THEN** the adapter returns a client error and performs no model work, substituting neither value

#### Scenario: One budget or two equal budgets are accepted
- **WHEN** a request supplies one valid budget or both spellings with the same valid value
- **THEN** the completion uses that budget

#### Scenario: The remaining context supersedes the historical fixed ceiling
- **WHEN** the remaining served context admits 97 tokens and the request asks for 97
- **THEN** the adapter accepts the budget rather than applying the old 96-token ceiling

The 2026-12-29 corrections in `docs/review-2026/corrections-2026-12-29.md` record both changes: `ec04189a715585d254e563c1d21121483a71f19d` raised `MAX_NEW` from 32 to 96 to leave room for the model's stop, then `qwen36-local-chat-api-05` replaced that fixed ceiling with the remaining-context bound.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-02 | PARTIAL | `src/local_chat_api.rs` | `tests/local_chat_api.rs` `a_body_above_the_old_cap_within_the_context_is_accepted` and `the_token_budget_closes_against_the_served_context` (a request over the budget is rejected, never silently truncated) - opt-in real-range case, NOT_RUN in CI |

### Requirement: Acceptance is the range-backed harness
<!-- id: qwen36-local-chat-api-03 -->

Acceptance for this capability SHALL rest on the range-backed harness against verified packed spans. The documented whole-file `serve-qwen36` CLI startup is not part of the accepted surface and SHALL stay an unchecked task until it is exercised end to end on a complete digest-verified model file.

#### Scenario: Whole-file startup is not presented as evidence
- **WHEN** this capability's evidence is reviewed
- **THEN** whole-file model startup beyond the range-backed harness is reported as unexercised, never as a passing scenario

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-03 | PARTIAL | `src/local_chat_api.rs` | `tests/gguf.rs` `real_answer_only_matches_independent_vocabulary` (the range-backed harness is the acceptance surface) - opt-in real-range case, NOT_RUN in CI |

### Requirement: The loopback server lists the model it is running
<!-- id: qwen36-local-chat-api-04 -->

The loopback-only adapter SHALL answer GET `/v1/models` and GET `/v1/models/{id}` for the model it is currently bound to, without opening a backend or running inference, behind the same local-client guard as the chat route.

#### Scenario: List the running model
- **WHEN** a local client sends GET `/v1/models`
- **THEN** HTTP success returns `object: "list"` carrying exactly the bound model's id with `object: "model"`, and no backend is opened

#### Scenario: One model by id
- **WHEN** a local client sends GET `/v1/models/<bound id>`, or any other id
- **THEN** the bound id returns the single model object and any other id is a `model_not_found` client error

#### Scenario: Wrong method and remote callers are refused
- **WHEN** a non-GET method targets the models route, or a non-local client requests any route
- **THEN** the reply is a `method_not_allowed` error advertising `Allow: GET`, or the existing `local_only` refusal, before any model state is touched

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-04 | PARTIAL | `src/local_chat_api.rs`, `src/local_chat_api/models.rs` | `tests/local_chat_api_models.rs` `models_route_lists_the_running_model_without_a_backend` (list, one bound id, unknown id `model_not_found`, no backend selection) |

### Requirement: Context-bounded request and response budgets
<!-- id: qwen36-local-chat-api-05 -->
The loopback adapter SHALL accept chat JSON bodies up to the served context's token capacity and SHALL accept any positive max_tokens or max_completion_tokens that fits the remaining context, refusing only what cannot fit, and the bound model listing SHALL advertise the served context.

#### Scenario: Body above the old fixed cap
- **WHEN** a local client sends a chat body larger than 64 KiB whose tokens fit the served context
- **THEN** the request is accepted and answered instead of refused with request_too_large

#### Scenario: Budget beyond the remaining context
- **WHEN** max_tokens or max_completion_tokens exceeds the remaining context after the prompt
- **THEN** the refusal names the served context, and the bound model listing reports that context

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-05 | PARTIAL | `src/local_chat_api/serve.rs`, `src/local_chat_api.rs` | `tests/local_chat_api.rs` `a_body_above_the_old_cap_within_the_context_is_accepted`, `the_token_budget_closes_against_the_served_context` and `unsupported_stream_options_and_http_version_are_rejected_before_inference` |

### Requirement: Responsive control routes during inference
<!-- id: qwen36-local-chat-api-06 -->
While one inference request is in flight, the loopback adapter SHALL still answer the control routes and SHALL answer a second concurrent inference request with the documented retryable overload class rather than leaving the connection unanswered.

#### Scenario: Listing during generation
- **WHEN** one client is generating and another sends GET /v1/models
- **THEN** the listing answers without waiting for the generation to finish

#### Scenario: Concurrent inference is retryable
- **WHEN** a second inference request arrives while one is in flight
- **THEN** it receives the retryable overload class, and the next request after the first completes succeeds

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-06 | PARTIAL | `src/local_chat_api/serve.rs`, `src/local_chat_api.rs` | `tests/local_chat_api_responsive.rs` `control_answers_during_generation_and_concurrent_inference_is_retryable` |
