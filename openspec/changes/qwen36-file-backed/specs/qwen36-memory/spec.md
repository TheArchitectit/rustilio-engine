## ADDED Requirements

### Requirement: Exact indexed memory categories and bounded file-backed execution
<!-- id: qwen36-file-backed-01 -->

The engine SHALL derive encoded sizes from its validated Qwen3.6 index and provide a distinct file-backed CPU prefix with bounded per-projection tile staging.

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Scenario: Indexed plan without tensor loads
- **WHEN** the pinned GGUF index is available
- **THEN** the plan reports logical object length, exact encoded payload total by known physical type, and separately bounded scope for the 4-layer prefix and 40-base-layer dense mixer matrices

#### Scenario: Alternate projection strategy preserves behavior
- **WHEN** the CPU evaluates the independently verified four-block prefix with its file-backed projection strategy
- **THEN** outputs, ordered experts, rollback and accepted mixer state meet the same oracle gates as resident execution
- **AND** denied packed projection bytes fail when read, attach no new state, and do not force an unbounded eager load

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-file-backed-01 | PARTIAL | `src/qwen36_block.rs`, `src/qwen36_memory.rs` | `tests/gguf.rs` `real_qwen36_four_block_stack_file_backed_matches_independent_oracle` (the file-backed stack runs over indexed categories) - opt-in real-range case, NOT_RUN in CI |
