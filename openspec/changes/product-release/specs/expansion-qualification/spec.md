
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements
### Requirement: Second graph qualifies through the same runtime
<!-- id: product-release-01 -->

Expansion qualification SHALL run one distinct second graph through the same request, operator and backend contracts as the release candidate, with an independent CPU oracle and no forked generation loop. The graph SHALL be Muse Glimmer 30B (dense, mixed quants, windowed attention) or Inkling-2-Mini (loop/SWA, GGUF or native), and its identity and header coupling SHALL be recorded.

#### Scenario: Second graph passes shared contract
- **WHEN** the chosen graph produces oracle-matched tokens and completes quality, tool and error cases through the shared contract
- **THEN** that graph may pass its own expansion gate

P6.2a SHALL be a separate release-envelope rerun on the GPU product path against the independent CPU oracle, with resource evidence; it SHALL consume nothing from the P5.2 device-path second-graph qualification as credit, none SHALL cross back, and it SHALL re-run what its own gate names; P6.2b SHALL additionally require the P5 rows for its device inference tracks (O-REV-1).
#### Scenario: Forked runtime or header-only pairing
- **WHEN** the graph needs a separate runtime path, or is paired to drafters or vision by filename or directory proximity
- **THEN** qualification stops and the graph remains unqualified

#### Scenario: P5.2 second graph offered as credit
- **WHEN** a P5.2 device-path second-graph result is offered as P6.2a evidence
- **THEN** the credit is refused and P6.2a reruns its own release envelope against the CPU oracle

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-01 | RECORD | `openspec/changes/product-release/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Expansion tracks are gated independently
<!-- id: product-release-02 -->

Native container, vision embedding parity, speculative verifier-only differential, product surfaces, multi-device and beyond-memory admission SHALL each have a separate gate, evidence record and owner. A pass in one track SHALL NOT be cited for another, and an unobserved track SHALL remain NOT_RUN.
#### Scenario: Independent track evidence
- **WHEN** one track has complete evidence for its exact asset and environment
- **THEN** only that track may pass and the others keep their own status
#### Scenario: Bundled or inherited claim
- **WHEN** a document or gate result treats one track's pass as evidence for another, or as a portfolio-wide release
- **THEN** the claim is rejected and the affected tracks return to NOT_RUN

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-02 | PARTIAL | `src/expansion_registry.rs`, `src/expansion_registry/proofs.rs`, `src/expansion_registry/error.rs`, `tests/expansion_registry.rs` (PT-0021) | NOT_RUN for real-asset expansion tracks until independent review of `openspec/changes/product-release/evidence/pt0021-expansion-tracks.md` and measured per-track cell runs |

### Requirement: Sidecars and partial assets fail closed
<!-- id: product-release-03 -->

A drafter or projector SHALL attach only when header facts couple it to the target, a partial shard set SHALL be rejected for admission, and adding or removing a drafter SHALL NOT change target output beyond the stated tolerance. Speculative acceptance SHALL NOT be reported as quality.
#### Scenario: Coupled sidecar is tested
- **WHEN** a header-coupled sidecar is added to a qualified target and the target output is unchanged
- **THEN** the sidecar path may pass its own gate
#### Scenario: Proximity, partial or acceptance claim
- **WHEN** a sidecar is paired by proximity, a partial set such as the 2/5 DeepSeek shards is offered, or acceptance is called quality
- **THEN** the asset or claim is rejected and the gate stays open

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-03 | RECORD | `openspec/changes/product-release/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |
