## ADDED Requirements

### Requirement: Live local SSE text
<!-- id: qwen36-local-chat-stream-01 -->
The existing loopback Chat Completions stream SHALL flush accepted text while shared decoding is in progress, with stable OpenAI-style chunk identity and explicit terminal stop information.

#### Scenario: Receive first text before next decode
- **WHEN** a supported real Qwen3.6 request asks for streaming and the client reads the first output while decoding is still active
- **THEN** the first text frame is visible before the next decode, and concatenating client content deltas matches the independently verified real continuation

#### Scenario: Terminal success and usage
- **WHEN** a stream finishes because of EOS, a token cap or a context cap
- **THEN** it emits the corresponding finish chunk, correct usage and exactly one `[DONE]`, with separate usage if explicitly requested

#### Scenario: Inference fails or the client disconnects
- **WHEN** inference fails after a partial output, or a write detects a disconnected client
- **THEN** the stream does not send or report a success completion; a still-connected failed request receives an error event, and a disconnected request abandons future decode work at the observed boundary
