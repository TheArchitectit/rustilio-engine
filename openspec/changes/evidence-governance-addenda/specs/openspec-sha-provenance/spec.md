
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Every openspec package carries a provenance record
<!-- id: ops-sha-01 -->

Every openspec change package SHALL carry a SHA provenance record: the authored-at tree SHA the package was written against, and the full-SHA evidence it cites. The provenance record SHALL be tracked in `openspec/SHA-PROVENANCE.md`, one entry per package, and SHALL name the package by its `openspec/changes/<change>` id. An authored-at SHA that is not yet fixed SHALL be recorded as `UNSET` until the release commit exists; it SHALL NOT be invented.

#### Scenario: Package is authored

- **WHEN** a change package is added or revised
- **THEN** its `openspec/SHA-PROVENANCE.md` entry names the authored-at tree SHA (or `UNSET`) and the full-SHA evidence it cites

#### Scenario: Provenance record is absent

- **WHEN** a change package has no `openspec/SHA-PROVENANCE.md` entry
- **THEN** the package is incomplete and the absence is reported, never treated as a pass

#### Scenario: Tree SHA is unknown

- **WHEN** the release commit does not exist yet
- **THEN** the entry records `UNSET` with the reason and is completed at the release commit, not filled with a guessed value

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ops-sha-01 | RECORD | `openspec/SHA-PROVENANCE.md` | NOT_RUN — no executable provenance-record check exists; the AIGGP gate that would consume the manifest is not yet wired (enforcement is review-time) |


### Requirement: Evidence citations are pinned to full SHAs
<!-- id: ops-sha-02 -->

A citation of committed work SHALL use a full 40-hex commit SHA. A moving reference — a branch name, a tag that is expected to move, or a relative link that resolves to the repository HEAD — SHALL NOT be used as a pin. This is the P0-01 lesson: a relative link that resolves to HEAD is not a pin and does not identify the bytes it claims to cite.

#### Scenario: Citation is pinned

- **WHEN** a package cites a baseline, a device record or another package's content
- **THEN** the citation names the full 40-hex commit SHA that contains it

#### Scenario: Relative link stands in for a pin

- **WHEN** a citation is a relative link that resolves to HEAD
- **THEN** the citation is rejected and replaced with the full-SHA pin

#### Scenario: Abbreviated SHA is offered as a pin

- **WHEN** a citation carries an abbreviated SHA where the full SHA is obtainable
- **THEN** the full SHA is required; the abbreviation is not a pin

#### Scenario: Full-SHA citation does not resolve

- **WHEN** a record on a scanned citation surface cites a 40-hex token that is not an object in this repository, or that resolves to an object type other than the one the citation claims
- **THEN** the citation is rejected as fabricated or misattributed, and the record is corrected with the resolving SHA and an errata line, never rewritten in place; a fabricated 40-hex expansion of a real commit is refused by resolution, which the abbreviation check alone cannot see

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ops-sha-02 | RECORD | `openspec/SHA-PROVENANCE.md` | `tests/citation_policy.rs` (`provenance_manifest_pin_columns_are_full_sha`: every manifest Last-commit and cited-evidence value is a full 40-hex SHA and the summary counts agree; `provenance_and_device_records_cite_no_abbreviated_sha`: every commit-shaped backticked token in the provenance record and the QA device records is a full 40-hex SHA; `no_abbreviated_sha_is_offered_as_a_pin`: an explicit pin predicate across the package/QA markdown and the manifest names a full SHA, with a detector self-test; `every_full_sha_citation_in_a_review_record_resolves`: every 40-hex backticked token in the independent review records under `openspec/changes/**/reviews/` is a `git cat-file` object of the type the citation claims — a commit citation is a commit — with a labelled external pin bounded at 8; `review_records_carry_no_new_abbreviated_sha`: the same records are a shrink-only abbreviation surface with a 13-row debt table for the 79 pre-clause references; `the_record_scans_refuse_a_fabricated_and_an_abbreviated_citation`: the negative control naming the 2026-12-30 fabricated expansion, the tree-as-commit case, the unlabelled foreign object and a new record's abbreviation). The surface is the tracked set (`git ls-files`), so an unlanded draft is neither gated nor silently accepted. Does NOT cover: free-form historical references in package prose outside the three named surfaces; a relative link that resolves to HEAD; or resolution of the provenance and QA records' historical SHAs, which this checkout no longer contains and which a resolution clause would wrongly reject — 51 of their 82 full-SHA tokens are absent objects. The 2026-12-24 device record's source revision is now described, not pasted, because its abbreviated object is not present in this checkout |


### Requirement: The proof ledger binds requirement to source sha256
<!-- id: ops-sha-03 -->

Where coded work exists for a requirement, the requirement SHALL be bound to its source file(s) by sha256 in `.guardrails/openspec-proof-ledger.json`, built and verified with `openspec_proof_gate.py --build` and `--check`. The ledger SHALL be the single digest format; no package SHALL hand-roll a competing digest. A requirement whose coded work carries no ledger binding SHALL be reported unproven, never silently green.

#### Scenario: Coded work is bound

- **WHEN** a requirement is implemented in a source file
- **THEN** the ledger records the requirement id, the source path and its sha256, and `--check` re-hashes and confirms the binding

#### Scenario: Ledger is missing

- **WHEN** no `.guardrails/openspec-proof-ledger.json` exists
- **THEN** the proof gate reports a hard failure and instructs `--build`, never a green pass

#### Scenario: A hand-rolled digest is proposed

- **WHEN** a package introduces its own digest scheme in place of the proof ledger
- **THEN** the scheme is rejected and the framework's proof ledger is the only format used

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ops-sha-03 | RECORD | `.guardrails/openspec-proof-ledger.json` | NOT_RUN — no repo test asserts the proof-ledger contract; the proof gate is framework tooling in the untracked overlay and Wave 3.6 marker binding is open |


### Requirement: Docs-only work records an explicit absence, not a proof
<!-- id: ops-sha-04 -->

A requirement with no coded work — documentation-only or record-only content — SHALL record an explicit absence in the proof surface. The recorded absence is a GAP with a named reason; it SHALL NOT be presented as a proof, and a requirement that is neither proven nor recorded-absent SHALL be a failure, never a silent omission.

#### Scenario: Docs-only requirement

- **WHEN** a requirement has no coded work
- **THEN** it records an explicit absence with a reason, and the proof gate reports it as a GAP, not as proven

A document-side implementation may be bound through the gap manifest only when it names its sha256 and the requirement id, and the binding is a binding certificate, never a completion certificate.

#### Scenario: Absence is presented as proof

- **WHEN** a recorded absence is counted as a proof of completion
- **THEN** the claim is rejected; an absence proves nothing

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ops-sha-04 | RECORD | `.guardrails/gap-features.json`, `.guardrails/spec-dispositions.json` | NOT_RUN — no repo test asserts the GAP/absent semantics; the proof gate and its controls are framework tooling in the untracked overlay |

### Requirement: Regeneration keeps ledgers and provenance current
<!-- id: ops-sha-05 -->

The proof ledger and `openspec/SHA-PROVENANCE.md` SHALL be regenerated in the same diff as any change to a marked source file or a package's normative content. `--build` SHALL be followed by `--check` before the change lands. A pin bump SHALL carry the proof-ledger rebuild. A stale ledger whose hashes no longer match the tree SHALL be a stop, not a formality.

#### Scenario: Marked source changes

- **WHEN** a source file carrying a `spec:` marker changes
- **THEN** the ledger is rebuilt and `--check` passes in the same diff

#### Scenario: Stale ledger

- **WHEN** the ledger's recorded hash disagrees with the current file
- **THEN** `--check` fails with hash-drift and the work stops until the ledger is rebuilt

#### Scenario: Regeneration drifts the pin

- **WHEN** a pin bump changes the cited bytes without a ledger rebuild
- **THEN** the change is rejected and the rebuild is required in the same diff

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ops-sha-05 | RECORD | `openspec/SHA-PROVENANCE.md`, `.guardrails/openspec-proof-ledger.json` | NOT_RUN — no same-diff regeneration check exists in the tracked tree; Wave 5.11 is open and the regeneration tool is framework tooling in the untracked overlay |

