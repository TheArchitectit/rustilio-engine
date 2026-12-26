## ADDED Requirements

### Requirement: Verified real packed head on a raw Qwen3.6 prefix
The CPU path SHALL derive complete finite logits from the indexed output matrix and select the next greedy vocabulary ID using the shared engine rule.

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN, its blocker the absent tolerance, owner `rustilio maintainers` and expiry `2027-01-25` (D-8 settlement).

**Tokenizer evidence.** Rust and the Python reference both invoke the same upstream Tokenizers implementation, so their agreement on prompt IDs and decoded pieces is wired evidence only. This requirement needs an independent tokenizer oracle before any PASS, and it is NOT_RUN until one exists.

#### Scenario: Independent logits and next token for the tested prefix
- **WHEN** the official pinned tokenizer encodes the raw prompt and two real embeddings pass through all base layers and the packed head
- **THEN** every vocabulary logit at each prefix position matches independent FP64 within the tracked table's approved bounds
- **AND** the greedy token IDs and checked decoded pieces match the reference

#### Scenario: Final head tile unavailable after a prefix
- **WHEN** the last vocabulary tile is not available in the checked range carrier
- **THEN** no accepted request position or base-layer state changes
- **AND** restoring verified bytes allows the same CPU step to match its reference
