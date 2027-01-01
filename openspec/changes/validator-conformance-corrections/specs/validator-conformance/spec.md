## ADDED Requirements

### Requirement: Structural edits preserve target contracts
<!-- id: validator-conformance-corrections-01 -->
A validator correction SHALL identify each target by package, requirement ID and file digest. It SHALL preserve behavior, ownership, refusal cases and closure state while bringing the statement within the pinned strict validator's limit.

#### Scenario: Exposure detail moves into scenarios
- **WHEN** TK-0132 restructures `product-loopback-08`
- **THEN** loopback remains the default, every exposure check still applies, and PT-0006 remains the runtime owner

#### Scenario: Token budget history moves into scenarios
- **WHEN** TK-0133 restructures `qwen36-local-chat-api-02`
- **THEN** conflicting budgets are rejected before inference and the remaining-context rule still supersedes the historical fixed ceiling

#### Scenario: Validation evidence
- **WHEN** TK-0134 reports the strict result
- **THEN** it names the validator version, both input files and their digests, and the before and after counts without claiming model qualification

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| validator-conformance-corrections-01 | PARTIAL | `scripts/partition-scopes.py` | `tests/test_slices_tracker.py` `test_scope_outputs_reproduce_the_published_files`, `test_missing_input_never_becomes_a_new_digest` and `test_regeneration_refuses_missing_or_renumbered_identities`; `openspec validate --all --strict` and the independent review of both targets are the wider gate and are not run here |
