
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Depth mixing across packed static layers
<!-- id: inkling2-static-prelude-01 -->
The Inkling static prelude SHALL run physical layers zero through four and preserve the original depth-bank state while each layer threads its own current residual and causal state.

#### Scenario: Five true static layers are independently checked
- **WHEN** exact pinned embeddings and packed weights are processed through five static layers over several token positions
- **THEN** the attention and MLP depth scores, real selected experts and resulting hidden activations agree with the independent oracle within declared tolerances

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-static-prelude-01 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_static.rs` `actual_inkling2_five_static_layers_match_the_independent_causal_stack` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |


### Requirement: Atomic static prelude step
<!-- id: inkling2-static-prelude-02 -->
The Inkling static prelude SHALL stage all five layers for a token before committing any new K/V or short-convolution state.

#### Scenario: A late read fails in the last static layer
- **WHEN** a required tensor range is denied after earlier layers stage the token
- **THEN** no layer advances and the restored range yields the same output as an uninterrupted reference traversal

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-static-prelude-02 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_static.rs` `actual_inkling2_five_static_layers_match_the_independent_causal_stack` asserts the atomic joint retry at every staged position and layer - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

