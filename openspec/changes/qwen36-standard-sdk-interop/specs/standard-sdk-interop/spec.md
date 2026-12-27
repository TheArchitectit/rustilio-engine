## ADDED Requirements

### Requirement: Official SDK interoperability on loopback
<!-- id: qwen36-standard-sdk-interop-01 -->

The bounded answer-only Chat Completions endpoint SHALL complete text JSON and live SSE calls made through explicitly qualified released, unmodified standard clients. Interoperability SHALL NOT be claimed for a client until it has completed at least one real packed-model call in each supported mode.

#### Scenario: Standard client reads both supported modes
- **WHEN** a client under the published compatibility gate sends a supported loopback request to the model
- **THEN** its normal API reads expected content, usage, and finish semantics; the stream ends through the SDK's own reader
- **AND** the scenario is NOT_RUN for a client whose only evidence is a controlled fixture or test double; the JavaScript client has no packed-model call and stays NOT_RUN until one exists

#### Scenario: A failed response is not mistaken for a successful answer
- **WHEN** a supported client receives a rejected request or an inference failure after a partial stream has started
- **THEN** the SDK distinguishes the failure and does not observe a success finish or usage for that request
- **AND** a forced failure from a controlled fixture proves only this refusal boundary and extends no interoperability claim

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-standard-sdk-interop-01 | PARTIAL | `src/local_chat_api.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
