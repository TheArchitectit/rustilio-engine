
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Final global visit of first core pass
<!-- id: inkling2-first-pass-completion-01 -->
The bounded CPU proof SHALL execute physical layer 17 with separate four-entry Q/K/V mixtures and MLP depth query and then stop. It SHALL NOT begin the second pass, execute coda layers, or produce logits.

#### Scenario: Independent global visit checks
- **WHEN** genuine causal positions execute through physical layer 17
- **THEN** the layer-17 queries, independent ordered routing and hidden output are checked under the unchanged bounds
- **AND** isolated same-input comparisons do not erase a chained deviation

#### Scenario: Late layer-17 read refusal
- **WHEN** the final layer-17 MLP convolution read fails
- **THEN** none of the eighteen staged layer states commit for the pending token and retry matches uninterrupted execution

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-first-pass-completion-01 | PARTIAL | `src/inkling2/layer_zero.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; fresh provider evidence and the full local suite/archive import stay open (tasks 3-4); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

