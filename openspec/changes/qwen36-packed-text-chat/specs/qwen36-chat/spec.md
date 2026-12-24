## ADDED Requirements

### Requirement: Pinned Qwen3.6 plain-text chat requests
<!-- id: qwen36-packed-text-chat-01 -->
The checked Qwen3.6 CPU model SHALL offer a typed text-only chat prompt matching the pinned packed Jinja for the supported subset. It SHALL preserve the existing raw completion path and reject malformed or unsupported content without silently changing its meaning.

#### Scenario: Render and encode known accepted histories
- **WHEN** valid typed messages and thinking options are provided
- **THEN** the rendered bytes and tokenizer IDs match independent evaluation of the exact packed template

#### Scenario: Keep protocol control separate from text
- **WHEN** input includes reserved delimiter text, an invalid role order, or mismatched template identity
- **THEN** the adapter rejects before inference

### Requirement: Shared chat termination
<!-- id: qwen36-packed-text-chat-02 -->
The chat request SHALL use the existing generation loop and grounded stop token policy rather than implement its own selector.

#### Scenario: A configured terminator wins
- **WHEN** the shared loop selects a configured chat end token
- **THEN** it returns EOS without emitting or feeding back that token, while preserving the raw caller's existing policy
