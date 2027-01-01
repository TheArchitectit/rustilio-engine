
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: First packed loop visit extends the prelude
<!-- id: inkling2-first-core-visit-01 -->
The engine SHALL execute physical layer six on the first pass with no cross-pass controller input, using the exact packed SWA, routed experts and learned two-entry then three-entry depth mixtures.

#### Scenario: First pass enters a depth block boundary
- **WHEN** a real token activation exits the six-layer prelude
- **THEN** the new bank entry participates in the MLP depth mixture instead of being directly added before the mixture, and runtime traces satisfy the independent reference with the declared precision bound

#### Scenario: Last range is missing
- **WHEN** the layer-six step fails after the six prelude layers have staged their work
- **THEN** no layer advances and retry matches an uninterrupted traversal

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-first-core-visit-01 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_first_core.rs` `actual_first_core_visit_uses_new_depth_bank_and_rolls_back_all_seven_layers` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

