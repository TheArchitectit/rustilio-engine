
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Pinned Qwen3.6 plain-text chat requests
<!-- id: qwen36-packed-text-chat-02 -->

The checked Qwen3.6 CPU model SHALL offer a typed text-only chat prompt matching the pinned packed Jinja for the supported subset.

#### Scenario: Render and encode known accepted histories
- **WHEN** valid typed messages and thinking options are provided
- **THEN** the rendered bytes and tokenizer IDs match independent evaluation of the exact packed template

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-packed-text-chat-02 | PARTIAL | `src/qwen36_chat.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |

### Requirement: The chat adapter preserves the raw completion path and rejects malformed input
<!-- id: qwen36-packed-text-chat-01 -->

It SHALL preserve the existing raw completion path and reject malformed or unsupported content without silently changing its meaning. **Tokenizer evidence.** Rust and the Python reference both invoke the same upstream Tokenizers implementation, so agreement on rendered bytes and token IDs is wired evidence only. This requirement needs an independent tokenizer oracle before any PASS, and it is NOT_RUN until one exists.

#### Scenario: Keep protocol control separate from text
- **WHEN** input includes reserved delimiter text, an invalid role order, or mismatched template identity
- **THEN** the adapter rejects before inference

### Requirement: Shared chat termination
<!-- id: qwen36-packed-text-chat-03 -->

The chat request SHALL use the existing generation loop and grounded stop token policy rather than implement its own selector.

#### Scenario: A configured terminator wins
- **WHEN** the shared loop selects a configured chat end token
- **THEN** it returns EOS without emitting or feeding back that token, while preserving the raw caller's existing policy

**EOS acceptance.** A configured terminator selected by the shared loop proves the stop contract only when a real run emits it. No accepted run has emitted a real Qwen EOS ID yet, so end-token acceptance is NOT_RUN; controlled shared-runtime fixtures cover the refusal and non-emission boundary only and SHALL NOT be recorded as a pass.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-packed-text-chat-03 | PARTIAL | `src/lib.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. The shared termination loop (Runtime stop/EOS acceptance) is `src/lib.rs`; the chat adapter is `src/qwen36_chat.rs`. Bound 2026-12-27. |
