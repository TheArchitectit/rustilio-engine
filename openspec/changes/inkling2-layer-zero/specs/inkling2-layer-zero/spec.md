
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Complete first physical Inkling layer
<!-- id: inkling2-layer-zero-01 -->
The shared packed Inkling adapter SHALL execute the embedding, static attention, queried depth residual, normalized routed MLP, post-MLP short convolution and residual sum for physical layer zero.

#### Scenario: Exact real model activations reach the first-layer output
- **WHEN** pinned embeddings, SWA and NVFP4 expert bytes process fixed token IDs in causal order
- **THEN** both branches, routing IDs, intermediate activations and final hidden values agree with the independent numerical reference

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-layer-zero-01 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_layer_zero.rs` `actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |


### Requirement: Layer state transaction
<!-- id: inkling2-layer-zero-02 -->
The first-layer adapter SHALL NOT advance its attention or MLP state when any required late range or operator fails.

#### Scenario: Final convolution read fails after expert compute
- **WHEN** an otherwise valid step cannot read the post-MLP convolution tensor
- **THEN** the same step can be retried from the prior state and reproduces the independent reference

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-layer-zero-02 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_layer_zero.rs` `actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically` asserts that a denied late range leaves position and history unchanged - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

