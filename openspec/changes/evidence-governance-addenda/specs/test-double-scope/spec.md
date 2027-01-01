
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Doubles are permitted only for refusal proofs
<!-- id: td-01 -->

A test double SHALL be used only to prove fail-closed, refusal, negative or error-boundary behaviour. It SHALL NOT be used to demonstrate a passing path.

#### Scenario: Refusal proof

- **WHEN** a refusal path needs a controllable failure that cannot be produced against the real component
- **THEN** a double may inject that failure

#### Scenario: Success path

- **WHEN** a passing path is proposed to be exercised through a double
- **THEN** the change is rejected, and the path is exercised against the real component or recorded `NOT_RUN`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| td-01 | PARTIAL | `tests/double_scope_policy.rs`, `openspec/changes/evidence-governance-addenda/design.md` | `tests/double_scope_policy.rs` `doubles_inject_failures_only` (no double returns a successful jit, preflight or probe result; doubles inject failures only) |


### Requirement: Doubles sit behind a real injected seam
<!-- id: td-02 -->

A double SHALL implement a seam the production type already exposes, as the `ProbeSources` seam in `src/driver.rs` does. A double SHALL NOT introduce a parallel production path, and production code SHALL NOT select a double through an environment variable, feature flag, registry or runtime switch.

#### Scenario: Seam exists

- **WHEN** a test injects a double
- **THEN** it passes through the same type the production code uses

#### Scenario: Production can select a double

- **WHEN** production code can load a test double
- **THEN** the change is rejected

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| td-02 | RECORD | `tests/double_scope_policy.rs`, `openspec/changes/evidence-governance-addenda/design.md` | `tests/double_scope_policy.rs` `doubles_implement_a_seam_the_production_type_exposes` and `production_cannot_select_a_double` |


### Requirement: Doubles live only under tests
<!-- id: td-03 -->

Doubles and fault fixtures SHALL live under `tests/`. They SHALL NOT appear in `src/`, in a shipped binary, in an operator surface, or in a claim presented as evidence.

#### Scenario: Double under src

- **WHEN** a double or fault fixture appears under `src/`
- **THEN** it is rejected and moved under `tests/` or removed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| td-03 | RECORD | `tests/double_scope_policy.rs`, `openspec/changes/evidence-governance-addenda/design.md` | `tests/double_scope_policy.rs` `every_double_type_is_defined_under_tests` and `legacy_suites_route_success_through_real_models` |


### Requirement: No claim may rest on a double
<!-- id: td-04 -->

No success, parity, throughput, quality or acceptance claim SHALL rest on a double. Such a claim SHALL cite a real run on its exact cell; without one the row SHALL be `NOT_RUN`.

#### Scenario: Acceptance or parity claim

- **WHEN** an acceptance or parity claim cites a fixture, fake, stub or simulated driver, device or server
- **THEN** the claim is rejected and the row returns to `NOT_RUN`

#### Scenario: Refusal claim

- **WHEN** a fail-closed claim cites a double
- **THEN** it may pass, provided it claims only the refusal behaviour and no success behaviour

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| td-04 | RECORD | `tests/claim_double_policy.rs`, `openspec/changes/evidence-governance-addenda/design.md` | `tests/claim_double_policy.rs` `no_closure_or_evidence_row_rests_a_claim_on_a_double` and `detector_rejects_a_success_claim_backed_by_a_double` |


### Requirement: Impersonating fixtures are removed
<!-- id: td-05 -->

A fixture that impersonates a runtime component — a driver, device, server, session or model — for the purpose of an acceptance result SHALL be forbidden. It SHALL be listed for removal or conversion to a real seam under `tests/` in the implementation wave, and the result it supported SHALL return to `NOT_RUN` until a real run replaces it.

#### Scenario: Impersonation found

- **WHEN** a fixture impersonates a runtime component to support a result
- **THEN** it is listed for removal and the result it supported is no longer presented as evidence

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| td-05 | RECORD | `openspec/changes/evidence-governance-addenda/design.md` | NOT_RUN — no test audits impersonating fixtures or their removal; Wave 3.1-3.2 is open |

