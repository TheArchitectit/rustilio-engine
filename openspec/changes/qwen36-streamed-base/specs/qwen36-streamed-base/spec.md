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
| qwen36-streamed-base-01 | PARTIAL | `src/qwen36_block.rs`, `src/qwen36_memory.rs` | `tests/gguf.rs` `real_qwen36_four_block_stack_file_backed_matches_independent_oracle` and `real_qwen36_full_base_decoder_matches_independent_oracle` - opt-in real-range cases, NOT_RUN in CI |
