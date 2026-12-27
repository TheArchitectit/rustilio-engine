
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Release evidence names the tested cell
<!-- id: local-inference-2026-01 -->

Every accepted release cell SHALL record the exact engine revision, artifact identity and whole-file digest when measured, input digests, model, quantisation, configuration, backend, operating system, driver, exact command, exit status and the independent result. A cell with a missing or mismatched field SHALL be recorded NOT_RUN with the field and owner named.

#### Scenario: Complete cell evidence

- **WHEN** a release cell is proposed for acceptance
- **THEN** its evidence bundle contains every identity, command, exit and result field above, and the artifact digest matches the object the run read

#### Scenario: Missing or mismatched identity

- **WHEN** any required field is absent, or the artifact digest does not match the object used in the run
- **THEN** the cell is recorded NOT_RUN with the field and owner named, and no release claim cites the cell

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-01 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Gate results use the PASS, FAIL and NOT_RUN vocabulary
<!-- id: local-inference-2026-02 -->

A gate result SHALL be PASS, FAIL or NOT_RUN. A workflow BLOCKED SHALL map to NOT_RUN with the blocker, owner and expiry named; a gate result SHALL never be BLOCKED, and an owner, reason or expiry SHALL never be invented.

#### Scenario: Missing or mismatched identity

- **WHEN** any required field is absent, or the artifact digest does not match the object used in the run
- **THEN** the cell is recorded NOT_RUN with the field and owner named, and no release claim cites the cell

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-02 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Evidence classes are explicit and never conflated
<!-- id: local-inference-2026-03 -->

Every release claim SHALL carry one evidence class: measured, inspected, inferred or unverified. NOT_RUN SHALL be a gate disposition and SHALL never be recorded as an evidence class. A claim SHALL NOT move from one class to another without a new recorded result.

#### Scenario: Mixed evidence bundle

- **WHEN** a bundle combines a measured performance result with an inspected code path or an inferred capacity estimate
- **THEN** each claim carries its own class and the inspected or inferred items are not presented as measured

#### Scenario: Gate disposition used as an evidence class

- **WHEN** a record uses NOT_RUN as an evidence class, or presents a gate disposition as a measured, inspected, inferred or unverified claim
- **THEN** the record is rejected and relabelled with one of the four permitted evidence classes

#### Scenario: Unlabelled or upgraded claim

- **WHEN** a release claim lacks an evidence class, or cites an earlier inference as a measurement
- **THEN** the release gate fails and the claim is removed or re-measured before the bundle proceeds

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-03 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Deterministic parity and no retry-to-pass
<!-- id: local-inference-2026-04 -->

A release candidate SHALL match an independent same-artifact reference at 100% exact deterministic token streams, stops and EOS on a fixed corpus. No tolerance SHALL apply to a token stream, stop or EOS. A single deterministic mismatch SHALL be FAIL.

#### Scenario: One deterministic mismatch

- **WHEN** any token, stop or EOS decision differs from the independent same-artifact reference on the fixed corpus
- **THEN** the cell is recorded FAIL and no retry of the same cell is accepted as a pass

#### Scenario: Quality and logits scored separately

- **WHEN** deterministic parity passes but task/tool quality or matched-position logits are evaluated
- **THEN** they carry their own predeclared tolerances and a failure in either is recorded separately, never averaged into parity

#### Scenario: Changed experiment

- **WHEN** a threshold, corpus, tolerance or configuration changes after a result
- **THEN** it is a new cell with the old and new values recorded, and the earlier FAIL remains on record

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-04 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Quality and logits are scored separately from parity
<!-- id: local-inference-2026-05 -->

Task and tool quality and finite logits on matched teacher-forced positions SHALL be scored separately under tolerances predeclared before the run.

#### Scenario: Quality and logits scored separately

- **WHEN** deterministic parity passes but task/tool quality or matched-position logits are evaluated
- **THEN** they carry their own predeclared tolerances and a failure in either is recorded separately, never averaged into parity

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-05 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A changed experiment is recorded as a new cell
<!-- id: local-inference-2026-06 -->

A changed experiment SHALL be recorded as a new cell, never as a retry-to-pass, and no threshold, corpus or tolerance SHALL change after the result.

#### Scenario: Changed experiment

- **WHEN** a threshold, corpus, tolerance or configuration changes after a result
- **THEN** it is a new cell with the old and new values recorded, and the earlier FAIL remains on record

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-06 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Daily-driver acceptance is measured on an owned complete artifact
<!-- id: local-inference-2026-07 -->

A daily-driver release SHALL be accepted only from a complete owned artifact, identity-checked, with measured quality, tool/error, resource and sustained-performance results at the ratified context and hardware envelope. P6.1 SHALL be a one-model, GPU-only milestone requiring measured P5 including the same-cell P5.2 primary; the CPU is a test oracle only, with no CPU product backend, serving or fallback.

#### Scenario: Ratified daily-driver cell passes

- **WHEN** the ratified daily-driver cell meets every declared quality, tool, error, resource and sustained-performance threshold in repeated runs with raw samples retained
- **THEN** the cell may be recorded PASS with its artifact identity and the exact commands used

#### Scenario: Prototype, sparse or unrun evidence

- **WHEN** the only evidence is a bounded sparse carrier, a prototype slice, a fixture, a header inspection or an unrun plan
- **THEN** the daily-driver gate records NOT_RUN or FAIL and no daily-driver release is claimed

#### Scenario: Missing or failed GPU P5 result

- **WHEN** measured P5 including the same-cell P5.2 primary qualification is absent, NOT_RUN or FAIL
- **THEN** P6.1 records NOT_RUN with the missing cell, blocker, owner and expiry, and no CPU or CPU-only release is claimed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-07 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Daily decode is compared with a matched owned reference
<!-- id: local-inference-2026-08 -->

Daily decode SHALL be compared with a matched owned Qwen4 reference on the same host, settings and quantisation: median decode not below the baseline median at both 8k and 32k, p10 not below 90% of the baseline p10, and no TTFT regression, with an absolute floor and representative deep-context and tool runs predeclared.

#### Scenario: Missing matched reference

- **WHEN** the matched owned Qwen4 reference cell, absolute floor or representative deep-context and tool runs are absent or not predeclared
- **THEN** the daily-driver decode gate records NOT_RUN with the missing field, blocker, owner and expiry (a workflow BLOCKED maps to NOT_RUN), and never PASS

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-08 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Expansion qualifications are independently gated
<!-- id: local-inference-2026-09 -->

Native containers, vision embedding parity, speculative verifier-only differential, additional product surfaces and multi-device placement SHALL each be qualified by their own gate. One expansion result SHALL NOT promote or demote another, and no P6.2 expansion SHALL feed the core daily-driver gate.

#### Scenario: One expansion qualifies

- **WHEN** an expansion gate passes on its own tested cell
- **THEN** only that expansion is recorded PASS and the core daily-driver evidence is unchanged

#### Scenario: One expansion fails or is not run

- **WHEN** an expansion gate fails or remains NOT_RUN
- **THEN** the result is recorded against that expansion only, and the core release claim neither absorbs the failure nor drops the row

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-09 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A platform claim requires a distinct second graph
<!-- id: local-inference-2026-10 -->

A distinct second graph under P6.2a SHALL be mandatory for any platform claim and SHALL NOT be optional, substituted by another expansion, or required for the P6.1 one-model release. P6.2a SHALL be a separate release-envelope rerun on the GPU product path against the independent CPU oracle, consuming no credit from the P5.2 second graph.

#### Scenario: Platform claim without the second graph

- **WHEN** a platform claim is proposed while P6.2a's second graph is absent, NOT_RUN or substituted by a P6.2b expansion
- **THEN** the platform claim is refused and the P6.1 one-model release remains unchanged

#### Scenario: P5.2 second graph offered as credit

- **WHEN** the P5.2 device-path second-graph record is offered as P6.2a evidence
- **THEN** it is not accepted as credit and P6.2a reruns its own release envelope on the GPU product path against the CPU oracle (O-REV-1)

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-10 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Release evidence contains no private or secret material
<!-- id: local-inference-2026-11 -->

A release-evidence bundle SHALL exclude private filesystem paths, host and user identifiers, fine-tune details, credentials, tokens, and third-party weights or benchmark data that cannot be redistributed.

#### Scenario: Shareable bundle

- **WHEN** a bundle is prepared for review or publication
- **THEN** host identity is reduced to a generic hardware class, paths are repository-relative, and secrets and non-redistributable payloads are absent

#### Scenario: Private or secret content found

- **WHEN** a bundle contains a private path, host or user name, credential, token, or a redistribution-rights question
- **THEN** the bundle is rejected before review and the item is resolved or removed, not redacted into a pass

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| local-inference-2026-11 | RECORD | `openspec/changes/local-inference-2026/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |
