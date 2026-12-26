## ADDED Requirements

### Requirement: Complete recurrent decoder-block behavior
The engine SHALL expose a checked first-block path for the pinned Qwen3.6 packed text layout, using the shared GGUF, recurrent mixer and MoE implementation.

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN, its blocker the absent tolerance, owner `rustilio maintainers` and expiry `2027-01-25` (D-8 settlement).

#### Scenario: First block evaluated on real checkpoint embeddings
- **WHEN** two interleaved requests submit the chosen actual embedding rows at successive positions
- **THEN** the two norm outputs, mixer output, residual and routed/shared MoE match an independent reference within the tracked table's approved tolerances
- **AND** routed experts match exactly in rank order and the final block output matches the reference

#### Scenario: Failed expert access does not consume a position
- **WHEN** an authenticated expert span is missing after provisional mixer evaluation
- **THEN** the call fails without modifying the request's previous recurrent state or position
- **AND** a retry at that position with valid coverage matches the reference
