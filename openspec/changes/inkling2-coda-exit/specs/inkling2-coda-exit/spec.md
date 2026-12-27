
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Final global coda visit
<!-- id: inkling2-coda-exit-01 -->

Layer 23 SHALL use independent Q/K/V depth mixtures, global attention with dynamic K/V taps, unchanged bank entries and the existing additive residual with unscaled Q8_0 expert storage.

#### Scenario: Actual packed global coda exit

- **WHEN** pinned provider ranges are used with isolated layer-22 input or linked Rust coda layers 18 through 22 from controlled predecessors
- **THEN** all tested dynamic attention and MLP fields SHALL satisfy their independent bounds and exact ordered selected experts SHALL match.

#### Scenario: Wrong query width or last convolution read denied

- **WHEN** the query has the wrong shape or the final convolution cannot be read
- **THEN** binding or stepping SHALL reject the request, and a failed step SHALL not advance the global visit and SHALL allow a bitwise matching retry.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-coda-exit-01 | PARTIAL | `src/inkling2/coda_entry.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; independent review and exact isolated/cumulative gates open (task 1.3); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

