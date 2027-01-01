
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Sensitive operational data is never tracked
<!-- id: ev-env-01 -->

Tracked files SHALL carry only sanitized text: no hostnames, usernames, personal absolute paths, serial numbers, private addresses, machine topology or hardware inventory. Sensitive operational data SHALL be recorded in the external infrastructure checkout (`infra-info`) and/or a local `infra-info/` drop covered by a tracked ignore rule. A tracked filename SHALL NOT encode a hostname.

#### Scenario: Operational detail is needed

- **WHEN** a record needs a host identifier, a private path or an inventory fact
- **THEN** the detail is written to `infra-info` and the tracked text cites a host class and a repo-relative path

#### Scenario: Host-named file or path

- **WHEN** a tracked file, its name, or a command line contains a hostname, username or personal absolute path
- **THEN** the change is rejected at review and the text is sanitized before it lands

#### Scenario: Local drop is used

- **WHEN** the local `infra-info/` drop holds operational detail
- **THEN** it is excluded by a tracked ignore rule and its contents are never quoted into tracked text

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ev-env-01 | RECORD | `scripts/topology_hygiene.py`, `CONTRIBUTING.md`, `docs/GPU-PLAN.md` | `tests/test_topology_hygiene.py` `test_host_identifiers_in_content_and_file_names_are_detected_and_redacted` and `test_local_infra_drop_is_ignored_and_not_scanned` (hostname, private address, DNS and node identifiers are detected and redacted, and the local drop is ignored) |


### Requirement: Evidence records carry no host identifiers
<!-- id: ev-env-02 -->

Every tracked evidence record SHALL identify its environment by host class and authorization reference, never by hostname, username, personal absolute path or serial. Commands SHALL be cited with repo-relative paths. A location that exists only on a local machine SHALL be described, never pasted.

#### Scenario: Device record names a machine

- **WHEN** a QA record, ledger row or report names a machine
- **THEN** it is rewritten with the host class and the authorization reference, and the raw identifiers stay in `infra-info`

#### Scenario: Local artifact is cited

- **WHEN** a writer cites a local digest, log or checkout location
- **THEN** the tracked text describes the location without reproducing the absolute path

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ev-env-02 | RECORD | `tests/evidence_envelope_policy.rs`, `CONTRIBUTING.md`, `ops/ci/GATES.md` | `tests/evidence_envelope_policy.rs` `evidence_records_carry_no_host_identifier`, `evidence_records_cite_no_personal_absolute_path` and `detector_catches_each_identifier_class` |


### Requirement: Out-of-envelope results are labelled history
<!-- id: ev-env-03 -->

A result produced outside the approved execution envelope SHALL be retained only as labelled history. It SHALL support no `PASS` or `FAIL` gate disposition, SHALL NOT be cited as acceptance, parity or performance evidence, and its retention SHALL NOT be recorded as an acceptance or waiver. Where no waiver exists, no disposition, owner or expiry SHALL be recorded for it.

#### Scenario: Out-of-envelope record retained

- **WHEN** a record exists from outside the approved envelope
- **THEN** it is labelled as history, out of envelope, supporting no claim, and any gate that would cite it is `NOT_RUN`

#### Scenario: An acceptance is inferred from retention

- **WHEN** tracked text treats a retained out-of-envelope record as accepted
- **THEN** the claim is rejected and the record keeps its history label

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ev-env-03 | RECORD | `ops/ci/GATES.md`, `docs/ALPHA.md`, `docs/qa/2026-12-24-cuda-device-parity.md`, `docs/qa/2026-12-24-nvrtc-generation-selection.md` | `docs/ALPHA.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It labels the 2026-12-24 fixture-parity record out-of-envelope history that supports no acceptance or qualification claim. The rule is applied at review and no test asserts it, so the row stays RECORD. |


### Requirement: Accepted device evidence names host class and authorization
<!-- id: ev-env-04 -->

A device result SHALL be accepted only when it names the host class, the recorded authorization reference that opened the window, the cell and the run-start identity. Until such an authorization exists the row SHALL be `NOT_RUN`. An owner, reason or expiry SHALL NOT be invented; where one is required and absent the record SHALL state `BLOCKED: architect input (see evidence-governance-addenda)`.

#### Scenario: Authorization absent

- **WHEN** no authorization reference exists for the cell
- **THEN** the row is `NOT_RUN` with the missing field named and no invented owner

#### Scenario: Authorization present

- **WHEN** the record names the authorization reference, the cell and the run-start identity
- **THEN** the result may be accepted without any host identifier

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ev-env-04 | PASS | `tests/test_device_result_acceptance.py` | `tests.test_device_result_acceptance` (2 tests) enforces the acceptance rule over the tracked device records: an accepted device result names its host class, authorization reference, cell and run-start identity, and a record that accepts nothing names its NOT_RUN disposition. The authorization reference now exists (the GPU-host policy in `docs/GPU-HOSTS.md` and the owner rulings it records), and the accepted cell records name the four fields. |


### Requirement: One evidence class per claim
<!-- id: ev-env-05 -->

Every claim SHALL carry exactly one evidence class: measured, inspected, inferred or unverified. `NOT_RUN` SHALL be a gate disposition and SHALL never be used as an evidence class. A claim SHALL NOT change class without a new recorded result.

#### Scenario: Misused vocabulary

- **WHEN** a record calls `NOT_RUN` an evidence class, or states a claim with no class
- **THEN** the record is rejected and relabelled from the four permitted classes

#### Scenario: Unlabelled external fact

- **WHEN** a document asserts an external fact without an evidence class
- **THEN** it is labelled unverified or removed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| ev-env-05 | RECORD | `CONTRIBUTING.md`, `docs/GPU-PLAN.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that the evidence-class labels are exactly four and that NOT_RUN is a gate disposition, never an evidence class. The rule is applied at review and no test asserts it, so the row stays RECORD. |

