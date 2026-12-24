## ADDED Requirements

### Requirement: Independently verified packed Qwen3.6 chat feedback
<!-- id: qwen36-chat-continuation-01 -->
The supported packed Qwen3.6 plain-text chat path SHALL feed the runtime's own selected chat tokens back into the checked CPU decoder and preserve the independently verified end-token policy.

#### Scenario: More than one emitted token from a real chat
- **WHEN** the verified text-chat prompt is evaluated with an allowance of at least three tokens
- **THEN** the emitted raw token sequence, decoded bytes, full vocabulary comparisons and observed stop reason match the independent reference

#### Scenario: A real chat request reaches the allocated context
- **WHEN** the same supported chat is run with a smaller context allowance than its new-token request
- **THEN** it returns the available prefix of emitted tokens and stops at the context boundary unless the model actually reaches an end token first
