
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Bounded first-pass physical static core segment
<!-- id: inkling2-first-core-static-01 -->
The adapter SHALL execute physical layers 7 through 10 on the first pass using the earlier two bank entries and the evolving current state without crossing into the first global core layer or reading repeat-pass controller tensors.

#### Scenario: Three-entry queries remain distinct across real layer visits
- **WHEN** fixed genuine token IDs advance through the first eleven physical layers
- **THEN** attention and MLP independently use the correct three bank entries and the recorded hidden outputs and expert selections agree with their independent reference under the unchanged tolerance

#### Scenario: Fault in the last static visit
- **WHEN** a required final layer-ten range is denied
- **THEN** no staged state is committed across the eleven layers and retry matches an uninterrupted traversal

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-first-core-static-01 | PARTIAL | `src/inkling2/layer_zero.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; local suite and cumulative package import open (task 4); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

