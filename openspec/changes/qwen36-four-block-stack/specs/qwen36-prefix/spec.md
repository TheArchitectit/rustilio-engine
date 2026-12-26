## ADDED Requirements

### Requirement: Exact first four Qwen3.6 text decoder blocks
The engine SHALL provide an independently testable bounded path from a checked packed embedding row through recurrent blocks 0 through 2 and full-attention block 3, including both norms, both residuals and the full MoE in all four blocks.

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN, its blocker the absent tolerance, owner `rustilio maintainers` and expiry `2027-01-25` (D-4 settlement).

#### Scenario: Actual checkpoint through both mixer kinds
- **WHEN** separately interleaved requests process the pinned embedding sequences
- **THEN** their four block boundaries, recurrent and attention state samples, cache keys and values, and MoE routing match a separate complete-prefix reference

#### Scenario: Last-block failure rolls back the entire step
- **WHEN** the fourth block cannot read a selected expert span after the first three blocks and its attention mixer were computed
- **THEN** all four layer positions, three recurrent matrices and histories, and all existing attention KV rows retain their previous accepted values
- **AND** a retry with the verified span matches the reference and consumes exactly one position
