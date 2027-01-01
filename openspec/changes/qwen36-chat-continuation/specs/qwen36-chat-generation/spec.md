
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Independently verified packed Qwen3.6 chat feedback
<!-- id: qwen36-chat-continuation-01 -->

The supported packed Qwen3.6 plain-text chat path SHALL feed the runtime's own selected chat tokens back into the checked CPU decoder and preserve the independently verified end-token policy.

#### Scenario: More than one emitted token from a real chat
- **WHEN** the verified text-chat prompt is evaluated with an allowance of at least three tokens
- **THEN** the emitted raw token sequence, decoded bytes, full vocabulary comparisons and observed stop reason match the independent reference

**Tokenizer evidence.** Rust and the Python reference both invoke the same upstream Tokenizers implementation, so agreement on prompt IDs and decoded bytes is wired evidence only. This requirement needs an independent tokenizer oracle before any PASS, and it is NOT_RUN until one exists.

#### Scenario: A real chat request reaches the allocated context
- **WHEN** the same supported chat is run with a smaller context allowance than its new-token request
- **THEN** it returns the available prefix of emitted tokens and stops at the context boundary unless the model actually reaches an end token first

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-chat-continuation-01 | PARTIAL | `src/qwen36_generate.rs`, `src/chat_template.rs` | `tests/gguf.rs` `real_chat_feedback_shared_loop`, `real_chat_feedback_full_logits` and `real_chat_prefix_uses_shared_generation` - opt-in real-range cases, NOT_RUN in CI |
