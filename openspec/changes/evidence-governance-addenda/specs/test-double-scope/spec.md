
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
| td-01 | PARTIAL | `openspec/changes/evidence-governance-addenda/design.md` | `tests/double_scope_policy.rs` (`doubles_inject_failures_only`: no `NvrtcSources` impl returns a compiled `Ok(())`; no test unwraps/expects a successful `preflight` or `resolve_from` through a non-real source; the NVRTC ordering tests inject compile failures only. `legacy_suites_route_success_through_real_models`: the runtime tie rule runs on `greedy_id`, the session recorder delegates scores to a real fixture, the chat successes run on `fixtures::Fixture` (`Contextual`/`Tiny`/`Residual`), and the inkling2 tile test reads an input table; the fabricated `Model`/`Session`/`LiveSession` and `Fixed` logit doubles are absent). Does NOT cover: a success expressed indirectly (an injected value rather than a `Result`), the test-only cuda_soname accepting loader under `src/` (a td-03 residual that can still exercise successful aliasing), or semantic proof that every refusal test is fail-closed — the scan is a static anti-pattern check. The driver `Fake` resolve success, the NVRTC compile/`try_ptx` success doubles, the fabricated qwen36 chat models and the runtime/session logit doubles were removed; success coverage now runs through the shipped deterministic models or the real seam, and the driver-acceptance half of nvrtc-sel-01 is `NOT_RUN` |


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
| td-02 | RECORD | `openspec/changes/evidence-governance-addenda/design.md` | `tests/double_scope_policy.rs` (`doubles_implement_a_seam_the_production_type_exposes`, `production_cannot_select_a_double`: the ProbeSources/NvrtcSources seams exist in src and the doubles implement those exact traits; no production file names a double; covers the preflight seams, not every seam in the tree) |


### Requirement: Doubles live only under tests
<!-- id: td-03 -->

Doubles and fault fixtures SHALL live under `tests/`. They SHALL NOT appear in `src/`, in a shipped binary, in an operator surface, or in a claim presented as evidence.

#### Scenario: Double under src

- **WHEN** a double or fault fixture appears under `src/`
- **THEN** it is rejected and moved under `tests/` or removed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| td-03 | RECORD | `openspec/changes/evidence-governance-addenda/design.md` | `tests/double_scope_policy.rs` (`every_double_type_is_defined_under_tests`: no double type under src, every double type under tests, fault fixtures under tests). The test-only fake functions in `cfg(test)` modules under `src/` are outside the assertion and stay open; `src/cuda_soname_tests.rs` still carries an accepting loader for successful-aliasing coverage, which O-REV-8 schedules for removal or a real-library seam |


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
| td-04 | RECORD | `openspec/changes/evidence-governance-addenda/design.md` | `tests/claim_double_policy.rs` (`no_closure_or_evidence_row_rests_a_claim_on_a_double`: no closure or evidence table row carries a success/parity/throughput/quality/acceptance word beside a double word without an explicit refusal/negative qualifier; `detector_rejects_a_success_claim_backed_by_a_double` is the detector self-test). Does NOT cover: a claim written in prose rather than a table row; a double named on a different row than the claim it backs; or whether a cited data fixture is a double at all (a fixture that inputs a real run on its cell is legitimate) — review-enforced |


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

