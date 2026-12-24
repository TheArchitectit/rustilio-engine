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
