
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: First repeated-layer cross-pass controller operators
<!-- id: inkling2-repeat-entry-controller-01 -->
The bounded diagnostic SHALL use four separate depth queries over the saved first-block output and final first-pass output. The four folded controllers SHALL use their own parameters and original unnormalized current and message values in the final combination.

#### Scenario: Previous-pass state drives the four messages
- **WHEN** checked first-pass predecessor values feed the repeated layer-6 boundary
- **THEN** message depth weights, vectors and controlled outputs are compared against independently decoded exact model ranges
- **AND** any controlled operator input is distinguished from end-to-end repeated-layer execution

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-repeat-entry-controller-01 | PARTIAL | `src/inkling2/repeat_entry.rs` | `tests/inkling2_repeat_entry.rs` `checked_repeat_entry_controllers_use_real_predecessor_banks_and_controlled_mlp_input` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |

