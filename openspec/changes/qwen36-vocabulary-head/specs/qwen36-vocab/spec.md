
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Verified real packed head on a raw Qwen3.6 prefix
<!-- id: qwen36-vocabulary-head-01 -->

The CPU path SHALL derive complete finite logits from the indexed output matrix and select the next greedy vocabulary ID using the shared engine rule.

#### Scenario: Independent logits and next token for the tested prefix
- **WHEN** the official pinned tokenizer encodes the raw prompt and two real embeddings pass through all base layers and the packed head
- **THEN** every vocabulary logit at each prefix position matches independent FP64 within the tracked table's approved bounds
- **AND** the greedy token IDs and checked decoded pieces match the reference

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

**Tokenizer evidence.** Rust and the Python reference both invoke the same upstream Tokenizers implementation, so their agreement on prompt IDs and decoded pieces is wired evidence only. This requirement needs an independent tokenizer oracle before any PASS, and it is NOT_RUN until one exists.

#### Scenario: Final head tile unavailable after a prefix
- **WHEN** the last vocabulary tile is not available in the checked range carrier
- **THEN** no accepted request position or base-layer state changes
- **AND** restoring verified bytes allows the same CPU step to match its reference

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-vocabulary-head-01 | PARTIAL | `src/qwen36_head.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
