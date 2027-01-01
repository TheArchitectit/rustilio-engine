
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Real raw-text Qwen3.6 shared generation
<!-- id: qwen36-greedy-generation-01 -->

The CPU Qwen3.6 adapter SHALL implement the existing prepared model/session interface and use its shared greedy generation loop to feed emitted IDs back into the checked base decoder and packed output head.

#### Scenario: Independently driven raw prompt
- **WHEN** the verified tokenizer encodes the pinned raw text prompt and the bounded CPU generates at least three raw new tokens
- **THEN** emitted IDs, decoded continuation text, and applicable stop reasons match the independent range-backed reference

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

**Tokenizer evidence.** Rust and the Python reference both invoke the same upstream Tokenizers implementation, so their agreement on the encoded prompt is wired evidence only. This requirement needs an independent tokenizer oracle before any PASS, and it is NOT_RUN until one exists.

#### Scenario: Rollback on missing real output tile
- **WHEN** a checked late output range cannot be read during prompt prefill or after an accepted prefix during decode
- **THEN** none of the failed call's layer positions or state becomes visible and a valid retry can continue from the original position

**EOS acceptance.** No accepted run has emitted a real Qwen end token; every stop path so far has ended on a token or context limit or on a controlled shared-runtime fixture. The stop-reason part of this requirement requires one real run that emits a Qwen EOS ID (`248046` or `248044`) and is NOT_RUN until that run exists; a fixture-built stop is fail-closed evidence only and SHALL NOT be recorded as a pass.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-greedy-generation-01 | PARTIAL | `src/lib.rs` (`Runtime` greedy loop), `src/qwen36_generate.rs` | `tests/gguf.rs` `real_qwen36_raw_greedy_uses_shared_loop`, `real_qwen36_raw_greedy_stops_at_context` and `real_qwen36_raw_greedy_rolls_back` - opt-in real-range cases, NOT_RUN in CI |
