## ADDED Requirements

### Requirement: Live local SSE text
<!-- id: qwen36-local-chat-stream-01 -->

The existing loopback Chat Completions stream SHALL flush accepted text while shared decoding is in progress, with stable OpenAI-style chunk identity and explicit terminal stop information.

#### Scenario: Receive first text before next decode
- **WHEN** a supported real Qwen3.6 request asks for streaming and the client reads the first output while decoding is still active
- **THEN** the first text frame is visible before the next decode, and concatenating client content deltas matches the independently verified real continuation

#### Scenario: Terminal success and usage
- **WHEN** a stream finishes because of a real token cap or a real context cap
- **THEN** it emits the corresponding finish chunk, correct usage and exactly one `[DONE]`, with separate usage if explicitly requested

#### Scenario: EOS termination stays NOT_RUN until a real run emits it
- **WHEN** a stream would finish because the model emits a Qwen end token
- **THEN** the success claim requires one real run that emits `248046` or `248044` and ends with the success finish
- **AND** no accepted run has emitted either ID, so this scenario is NOT_RUN; a controlled shared-runtime EOS fixture is fail-closed evidence only and cannot close it

#### Scenario: Inference fails or the client disconnects
- **WHEN** inference fails after a partial output, or a write detects a disconnected client
- **THEN** the stream does not send or report a success completion; a still-connected failed request receives an error event, and a disconnected request abandons future decode work at the observed boundary
- **AND** a forced inference failure injected by a controlled fixture establishes this error boundary only, never a success or terminal-stop claim

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-local-chat-stream-01 | PARTIAL | `src/local_chat_api.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
