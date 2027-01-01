
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Isolated Inkling output depth and sampled logits
<!-- id: inkling2-sampled-output-head-01 -->

The head SHALL bind checked external Inkling-2-Mini F32 query and normalizer tensors and Q8_0 output rows. For model-range finite inputs with finite FP32 intermediates it SHALL compute the five-state output depth mix and normalize it, and score bounded contiguous unpadded rows in order using BF16-expanded weights and the output softcap.

#### Scenario: Actual packed rows and controlled output state geometry

- **WHEN** the exact packed input is used on the five tested output-state groups and sampled row IDs
- **THEN** the depth weights, mixed and normalized states, and bounded logits SHALL match the independent proof within its stated bounds.

#### Scenario: Padding and failed projection

- **WHEN** a request includes padded IDs, a malformed span or state, unavailable bytes, overflowing FP32 intermediates or an invalid backend result
- **THEN** the isolated operation SHALL fail without returning scores; invalid span, shape or nonfinite input values SHALL fail before requesting packed bytes.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-sampled-output-head-01 | PARTIAL | `src/inkling2/output_head.rs` | `tests/inkling2_output_head.rs` `actual_inkling_cpu_output_depth_and_sampled_head_with_unpadded_bounds` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

