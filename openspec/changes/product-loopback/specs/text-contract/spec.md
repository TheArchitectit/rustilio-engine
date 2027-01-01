## ADDED Requirements

### Requirement: Pack-scoped text, stop and reasoning contract
<!-- id: product-loopback-04 -->

The engine SHALL derive tokenizer specials, chat template revision, EOS/stop set, context and output bounds and reasoning mode from the pinned pack revision and the declared service limits serving the request, and SHALL treat family names and file headers as candidate metadata rather than contract evidence.
#### Scenario: A supported pack renders and stops as declared
- **WHEN** a request targets the pinned Qwen4 35B-A3B contract with reasoning disabled, or the pinned Muse Glimmer 30B or Inkling-2-Mini second graph under its own contract
- **THEN** the rendered prompt, emitted token IDs, stop set and finish reason match the independent pack oracle, and no reasoning channel appears for a disabled request
#### Scenario: An undeclared mode or mismatched pack is rejected
- **WHEN** the request asks for reasoning, a stop string or a template option the pinned pack revision does not declare, or the served pack identity does not match the contract
- **THEN** the request fails before model work with a stable client error, with no fallback pack and no silent mode change

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-04 | RECORD | `src/chat_template.rs`, `src/local_chat_api/qwen35.rs`, `src/qwen_tokenizer.rs` | `tests/test_text_contract.py` `the_oracle_stop_set_comes_from_the_contract`, `a_disabled_request_carries_no_reasoning_marker`, `declared_specials_map_to_their_exact_ids`, `stop_scan_holds_back_a_partial_prefix` and `no_payload_ever_contains_a_control_marker` |

### Requirement: Structured tool dialect and malformed input
<!-- id: product-loopback-05 -->

The engine SHALL emit a tool call only as one complete, schema-valid typed event in the pack's declared dialect, SHALL reject unknown request fields and malformed requests before inference, and SHALL NOT promote partial tool JSON or hidden channel text to answer text.
#### Scenario: A complete call and its result round-trip
- **WHEN** a supported request declares tools and the model emits a complete call followed by a tool result
- **THEN** the response carries one typed event with stable identity and exact arguments, and the result is rendered back under the same pack template
#### Scenario: Malformed or incomplete input fails truthfully
- **WHEN** JSON is malformed, a field is unknown, roles or content types are unsupported, the body exceeds its bound, or a tool call is split or schema-invalid
- **THEN** the request ends with its documented non-success class, no assistant text or partial call is emitted, no session remains, and the server accepts the next valid request

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-05 | RECORD | `src/chat_template.rs`, `src/qwen_chat.rs` | `tests/test_text_contract.py` `a_complete_call_becomes_one_typed_event`, `a_complete_call_carries_no_answer_text`, `a_tool_result_renders_back_under_the_same_template`, `malformed_calls_are_typed_rejections_with_no_answer_text` and `tool_surface_is_strict_and_declared` |

### Requirement: Differential JSON and SSE semantics
<!-- id: product-loopback-06 -->

The same accepted request SHALL yield equivalent content, usage, stop reason and request identity in JSON and SSE; SSE SHALL emit exactly one terminal marker and SHALL NOT send a success finish after an error, cancellation or disconnect.
#### Scenario: One corpus agrees across transports
- **WHEN** the shared corpus is sent once non-streaming and once streaming under the same pack contract
- **THEN** normalized output, usage and finish reason are equal, streaming text is flushed before the next decode, and the stream ends with exactly one terminal marker
#### Scenario: Failure after partial output stays a failure
- **WHEN** inference fails, the client cancels or the socket disconnects after partial output
- **THEN** neither transport reports a successful finish or usage for that request, and a still-connected client receives the declared error path

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-06 | RECORD | `src/local_chat_api.rs`, `src/local_chat_api/qwen35.rs` | `tests/test_transport_contract.py` `accepted_cases_normalize_equal_across_transports`, `every_case_runs_through_both_transports`, `openai_sse_emits_exactly_one_terminal_marker`, `anthropic_sse_success_has_message_stop_and_no_done`, `disconnect_has_no_terminal_marker_and_no_finish` and `pre_stream_failure_is_json_on_both_transports` |

### Requirement: Declared API and client limits
<!-- id: product-loopback-07 -->

The endpoint SHALL publish and enforce a versioned limits manifest covering routes, HTTP version, body bound, model IDs, context and output bounds, supported fields and status classes, and SHALL qualify only pinned client versions against it.
#### Scenario: A manifest-conforming client reads both modes
- **WHEN** a request stays inside the manifest and is sent by a pinned OpenAI Python, OpenAI JavaScript or Anthropic client
- **THEN** that client reads the declared content, usage and finish through its normal API path
#### Scenario: An unqualified client or over-limit request is refused
- **WHEN** an unqualified SDK version, route, field or over-limit body is used
- **THEN** the endpoint returns its documented rejection without implicit fallback, external service contact or a success envelope

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-07 | RECORD | `src/local_chat_api.rs` | `tests/test_transport_contract.py` `exactly_three_pinned_clients`, `every_declared_rejection_is_in_the_manifest`, `manifest_routes_cover_every_accepted_corpus_path` and `tests/test_text_contract.py` `context_bound_agrees_with_declared_geometry`, `unmeasured_packs_are_not_ready_and_name_a_blocker` |
