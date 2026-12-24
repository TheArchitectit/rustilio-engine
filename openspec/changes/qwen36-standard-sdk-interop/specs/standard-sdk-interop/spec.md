## ADDED Requirements

### Requirement: Official SDK interoperability on loopback
<!-- id: qwen36-standard-sdk-interop-01 -->
The bounded answer-only Chat Completions endpoint SHALL complete text JSON and live SSE calls made through explicitly qualified released, unmodified standard clients.

#### Scenario: Standard client reads both supported modes
- **WHEN** a client under the published compatibility gate sends a supported loopback request to the model
- **THEN** its normal API reads expected content, usage, and finish semantics; the stream ends through the SDK's own reader

#### Scenario: A failed response is not mistaken for a successful answer
- **WHEN** a supported client receives a rejected request or an inference failure after a partial stream has started
- **THEN** the SDK distinguishes the failure and does not observe a success finish or usage for that request
