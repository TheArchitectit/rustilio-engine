## ADDED Requirements

### Requirement: Verified real packed head on a raw Qwen3.6 prefix
<!-- id: qwen36-vocabulary-head-01 -->
The CPU path SHALL derive complete finite logits from the indexed output matrix and select the next greedy vocabulary ID using the shared engine rule.

#### Scenario: Independent logits and next token for the tested prefix
- **WHEN** the official pinned tokenizer encodes the raw prompt and two real embeddings pass through all base layers and the packed head
- **THEN** every vocabulary logit at each prefix position matches independent FP64 within the declared bounds
- **AND** the greedy token IDs and checked decoded pieces match the reference

#### Scenario: Final head tile unavailable after a prefix
- **WHEN** the last vocabulary tile is not available in the checked range carrier
- **THEN** no accepted request position or base-layer state changes
- **AND** restoring verified bytes allows the same CPU step to match its reference
