
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Exact first four Qwen3.6 text decoder blocks
<!-- id: qwen36-four-block-stack-01 -->

The engine SHALL provide an independently testable bounded path from a checked packed embedding row through recurrent blocks 0 through 2 and full-attention block 3, including both norms, both residuals and the full MoE in all four blocks.

#### Scenario: Actual checkpoint through both mixer kinds
- **WHEN** separately interleaved requests process the pinned embedding sequences
- **THEN** their four block boundaries, recurrent and attention state samples, cache keys and values, and MoE routing match a separate complete-prefix reference

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Scenario: Last-block failure rolls back the entire step
- **WHEN** the fourth block cannot read a selected expert span after the first three blocks and its attention mixer were computed
- **THEN** all four layer positions, three recurrent matrices and histories, and all existing attention KV rows retain their previous accepted values
- **AND** a retry with the verified span matches the reference and consumes exactly one position

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-four-block-stack-01 | PARTIAL | `src/qwen36_block.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
