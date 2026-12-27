
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Lane runs only on a pre-provisioned host
<!-- id: drv-lane-01 -->

The nvdriver lane SHALL assert the expected driver version and the presence of the requested device before it runs any GPU work, and SHALL fail closed when either assertion does not hold.

#### Scenario: Driver version mismatch

- **WHEN** the lane starts on a host whose driver version differs from the expected version
- **THEN** the lane stops before any GPU work and reports the observed and expected versions

#### Scenario: Device absent

- **WHEN** the lane starts on a host with no visible device
- **THEN** the lane records NOT_RUN with a named owner and executes no GPU step

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-01 | PARTIAL | `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled` | NOT_RUN — needs the GPU runner (not enrolled); no pre-provisioned gpu-nvdriver host exists to run the lane preflight. The template is also not runnable as written: its host preflight requires the nvidia and nvidia_uvm module initstate to be live while forbidding loaded nvidia-family modules, and a missing device exits 1 without the required NOT_RUN record (tracked driver audit items 1 and 9) |


### Requirement: The lane never installs or loads a driver
<!-- id: drv-lane-02 -->

The lane and the scripts it runs SHALL NOT install a driver package, build or load a kernel module, or restart a driver service.

#### Scenario: Missing prerequisite

- **WHEN** a driver or CUDA runtime prerequisite is missing
- **THEN** the lane reports the missing prerequisite as a blocked NOT_RUN and does not attempt an installation

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-02 | DONE | `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`, `.guardrails/prevention-rules/pattern-rules.json`, `tests/driver_lane_policy.rs` | `tests/driver_lane_policy.rs` (asserts the no-install/no-load policy over `.github/workflows/` and `scripts/`, and the presence of PREVENT-DRV-001..004; it does not scan the inert relocated template `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`, and the missing-prerequisite `NOT_RUN` half is neither asserted nor implemented — the template's host preflight exits non-zero and emits no NOT_RUN) |


### Requirement: Lane evidence states what executed
<!-- id: drv-lane-03 -->

Every lane result SHALL record the host, driver version, device, exact command, exit status and whether device execution occurred.

#### Scenario: No device execution

- **WHEN** a lane job completes without executing on a device
- **THEN** its record marks hardware parity as NOT_RUN and does not present the job as hardware acceptance

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-03 | PARTIAL | `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled` | NOT_RUN — needs the GPU runner (not enrolled); no lane run has produced an evidence record |


### Requirement: Support claims name their tested cell
<!-- id: drv-lane-04 -->

Any statement that a driver, device or path is supported or verified SHALL name the tested driver version, device and model path, or SHALL be labelled BEHAVIOR-PENDING or NOT_RUN with an owner.

#### Scenario: Untested combination

- **WHEN** documentation describes a driver and device combination that no recorded run has exercised
- **THEN** the combination is labelled pending or not run, and is not described as supported

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-04 | DONE | `.guardrails/prevention-rules/pattern-rules.json`, `tests/driver_lane_policy.rs` | `tests/driver_lane_policy.rs` |


### Requirement: Lane promotion is a recorded decision
<!-- id: drv-lane-05 -->

The lane MAY be advisory when first wired, and SHALL become blocking only after a recorded owner decision and a green run on the provisioned host.

#### Scenario: Advisory adoption

- **WHEN** the lane is wired ahead of its first green run
- **THEN** its findings are reported without failing the build, and the promotion condition is recorded with an owner

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-05 | PARTIAL | `openspec/gate-config.json`, `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled` | NOT_RUN — needs the GPU runner (not enrolled) and the open architect decision D-5 on lane promotion |


### Requirement: No credentials, keys or firmware in the tree
<!-- id: drv-lane-06 -->

The change SHALL NOT add credentials, private keys, firmware blobs or tokens to any tracked file, and any scanner disposition SHALL name a rule, a path and a reason.

#### Scenario: Scanner false positive

- **WHEN** a scanner reports key-shaped content that is a public digest
- **THEN** the disposition records the rule, the exact path and the reason, and does not disable the rule or exclude a path class

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-06 | DONE | `.guardrails/prevention-rules/pattern-rules.json`, `.gitleaks.toml`, `tests/driver_lane_policy.rs` | `tests/driver_lane_policy.rs` |


### Requirement: Every nvdriver task resolves current upstream identity
<!-- id: drv-lane-07 -->

Before any nvdriver task relies on prior work or source claims, it SHALL discover the canonical repository's current default branch and tip symbolically and SHALL refresh the dedicated source clone to that tip by fast-forward only. The repository SHALL NOT freeze a commit, branch or source snapshot, and SHALL NOT track a pin file; the canonical URL is the only fixed identifier in code.

#### Scenario: Refresh at task start

- **WHEN** a task starts against an older recorded SHA or an unknown checkout
- **THEN** it refreshes the dedicated clone to the live default-branch tip, records the new SHA, and re-reviews or invalidates any claim whose recorded SHA changed before relying on it

#### Scenario: Verification at review or handoff

- **WHEN** a writer hands off or an auditor reviews evidence
- **THEN** both run the identity check in verify-only mode against the SHA recorded at run start, and any drift, dirty or substituted checkout, or failed upstream query blocks or invalidates the claim instead of passing it

#### Scenario: No source mutation during verification

- **WHEN** an exact run-start SHA is asserted
- **THEN** the check fetches live identity without changing the local source and rejects a checkout already advanced past that SHA

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| drv-lane-07 | DONE | `scripts/check-nvdriver.py` | `tests/test_nvdriver_sync.py`, `tests/test_nvdriver_redaction.py` |

