## ADDED Requirements

### Requirement: Verified file-backed CPU base decoder state evolution
<!-- id: qwen36-streamed-base-01 -->

The checked Qwen3.6 CPU base decoder SHALL use exactly 40 base blocks in the indexed order and compute the final normalization, excluding MTP and output logits from this path.

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Scenario: Real embedding rows across the entire installed decoder graph
- **WHEN** the checked CPU decoder receives the pinned sequence under the bounded range corpus
- **THEN** each block boundary and exact routed choices match independent computation, and the final normalized hidden state matches its reference

#### Scenario: Error at the last block does not advance the base sequence
- **WHEN** a selected actual expert span at the last base block is denied after a prefix was accepted
- **THEN** all prior recurrence and KV state and positions remain unchanged until a successful verified retry

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-streamed-base-01 | PARTIAL | `src/qwen36_block.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
