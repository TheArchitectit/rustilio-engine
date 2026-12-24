## ADDED Requirements

### Requirement: Real raw-text Qwen3.6 shared generation
<!-- id: qwen36-greedy-generation-01 -->
The CPU Qwen3.6 adapter SHALL implement the existing prepared model/session interface and use its shared greedy generation loop to feed emitted IDs back into the checked base decoder and packed output head.

#### Scenario: Independently driven raw prompt
- **WHEN** the verified tokenizer encodes the pinned raw text prompt and the bounded CPU generates at least three raw new tokens
- **THEN** emitted IDs, decoded continuation text, and applicable stop reasons match the independent range-backed reference

#### Scenario: Rollback on missing real output tile
- **WHEN** a checked late output range cannot be read during prompt prefill or after an accepted prefix during decode
- **THEN** none of the failed call's layer positions or state becomes visible and a valid retry can continue from the original position
