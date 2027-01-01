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
| qwen36-local-chat-api-01 | PARTIAL | `src/local_chat_api.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |

### Requirement: Token budget precedence is rejection, not override
<!-- id: qwen36-local-chat-api-02 -->

The adapter SHALL accept `max_completion_tokens`, `max_tokens`, or both only when both spellings carry the same value in the supported 1 to 96 range. A pair whose values disagree SHALL be rejected before inference; neither spelling may silently override the other.

Dated correction 2026-12-29: the ceiling this requirement states was 32 when written; `ec04189` raised the shared `MAX_NEW` to 96 so a request can ask for 32 tokens and still reach the model's own stop, and the range above follows the source. See `docs/review-2026/corrections-2026-12-29.md`.
Correction, 2026-12-29: the `1 to 96` ceiling stated above is superseded by the remaining-context bound in `qwen36-local-chat-api-05`. The adapter now accepts any positive budget that fits the remaining served context and refuses only what cannot fit; the 96 figure records the earlier fixed-ceiling rule and is no longer the enforcement. See `docs/review-2026/corrections-2026-12-29.md`.

#### Scenario: Conflicting budgets are refused
- **WHEN** a request supplies `max_completion_tokens` and `max_tokens` with different values
- **THEN** the adapter returns a client error and performs no model work, substituting neither value

#### Scenario: One budget or two equal budgets are accepted
- **WHEN** a request supplies one valid budget from 1 to 96, or both spellings with the same value
- **THEN** the completion uses that budget

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-02 | PARTIAL | `src/local_chat_api.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |

### Requirement: Acceptance is the range-backed harness
<!-- id: qwen36-local-chat-api-03 -->

Acceptance for this capability SHALL rest on the range-backed harness against verified packed spans. The documented whole-file `serve-qwen36` CLI startup is not part of the accepted surface and SHALL stay an unchecked task until it is exercised end to end on a complete digest-verified model file.

#### Scenario: Whole-file startup is not presented as evidence
- **WHEN** this capability's evidence is reviewed
- **THEN** whole-file model startup beyond the range-backed harness is reported as unexercised, never as a passing scenario

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-03 | PARTIAL | `src/local_chat_api.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |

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
| qwen36-local-chat-api-04 | PARTIAL | `src/local_chat_api.rs`, `src/local_chat_api/models.rs` | NOT_RUN - `tests/local_chat_api_models.rs` (`models_route_lists_the_running_model_without_a_backend`: drives list, one bound id, unknown id `model_not_found`, non-GET `405` with `Allow: GET`, Origin `403` and foreign-Host `403` over a real socket, its backend counting and refusing every entry point, with a control chat request proving the counter can move; landed `3978062..ccbca64`, ledger rebound `de0ddd1`, read-only code review ACCEPT at `de0ddd1` per `openspec/changes/qwen36-local-chat-api/reviews/pt0023-models-route.md`; suite NOT executed at a recorded head by that review). Does NOT cover: cargo/test execution at this head; non-loopback peer refusal is asserted via Host/Origin headers, not a real off-host socket; the listing is the bound id only |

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
| qwen36-local-chat-api-05 | NOT_RUN | NOT_RUN | NOT_RUN - registered for PT-0025; the context-bounded body and token budgets and the advertised context land through that partition |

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
| qwen36-local-chat-api-06 | NOT_RUN | NOT_RUN | NOT_RUN - registered for PT-0025; the worker-thread serving, the inference mutex and the retryable overload land through that partition |


### Requirement: Split qwen36-local-chat-api-02 without changing its owner
<!-- id: qwen36-local-chat-api-07 -->
The Qwen36 API correction SHALL preserve qwen36-local-chat-api-02 ownership and move dated correction detail into its existing scenarios without changing the id or weakening the request contract.

#### Scenario: Original requirement remains owned by its package
- **WHEN** the long requirement is corrected for the pinned validator
- **THEN** its existing id and owning change remain unchanged

#### Scenario: Details are moved into scenarios
- **WHEN** examples, scope lists or dated correction detail exceed the validator limit
- **THEN** that detail is represented in scenarios and the requirement text remains within the pinned limit

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-api-07 | PARTIAL | openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md and qwen36-local-chat-api/tasks.md | pinned openspec validate; independent package-scope review |
