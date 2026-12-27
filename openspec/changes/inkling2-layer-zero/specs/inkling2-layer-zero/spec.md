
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
| inkling2-layer-zero-01 | PARTIAL | `src/inkling2/layer_zero.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; every task box is checked but no promotion review record exists; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Layer state transaction
<!-- id: inkling2-layer-zero-02 -->
The first-layer adapter SHALL NOT advance its attention or MLP state when any required late range or operator fails.

#### Scenario: Final convolution read fails after expert compute
- **WHEN** an otherwise valid step cannot read the post-MLP convolution tensor
- **THEN** the same step can be retried from the prior state and reproduces the independent reference

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-layer-zero-02 | PARTIAL | `src/inkling2/layer_zero.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the state-transaction half is asserted only in the ignored real-range test; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

