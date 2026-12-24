## ADDED Requirements

### Requirement: Exact first four Qwen3.6 text decoder blocks
<!-- id: qwen36-four-block-stack-01 -->
The engine SHALL provide an independently testable bounded path from a checked packed embedding row through recurrent blocks 0 through 2 and full-attention block 3, including both norms, both residuals and the full MoE in all four blocks.

#### Scenario: Actual checkpoint through both mixer kinds
- **WHEN** separately interleaved requests process the pinned embedding sequences
- **THEN** their four block boundaries, recurrent and attention state samples, cache keys and values, and MoE routing match a separate complete-prefix reference

#### Scenario: Last-block failure rolls back the entire step
- **WHEN** the fourth block cannot read a selected expert span after the first three blocks and its attention mixer were computed
- **THEN** all four layer positions, three recurrent matrices and histories, and all existing attention KV rows retain their previous accepted values
- **AND** a retry with the verified span matches the reference and consumes exactly one position
