## ADDED Requirements
### Requirement: Daily-use release requires a complete owned model and measured envelope
<!-- id: product-release-04 -->

The release gate SHALL name one complete owned candidate with device, inode, length, whole-file hash and header-coverage state, and SHALL require actual P0-P4 measurements plus measured P5 including the same-cell P5.2 primary; product inference is GPU-only on open GGUF and the CPU is an oracle only, with no CPU product backend, serving or fallback. Header metadata alone SHALL NOT satisfy fit, completeness, sidecar pairing or usable context.
#### Scenario: Complete candidate and measurements
- **WHEN** the Qwen4 35B-A3B candidate identity, complete header coverage, declared context, actual P0-P4 measurements and the measured P5 result including the same-cell P5.2 primary are present
- **THEN** the candidate may enter the daily-use quality, tool, error and performance gates
#### Scenario: Header-only or missing evidence
- **WHEN** any identity field, completeness state, context measurement, envelope measurement or the measured P5 result is absent
- **THEN** the gate records `NOT_RUN` with the missing cell, blocker, owner and expiry (a `BLOCKED` workflow status maps to `NOT_RUN`), and the candidate is not described as daily usable or released
#### Scenario: GPU P5 path absent
- **WHEN** no qualified GPU backend or no same-cell P5.2 primary result exists
- **THEN** the gate is `NOT_RUN` and no CPU or CPU-only release is claimed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-04 | PARTIAL | `src/daily_acceptance.rs`, `src/daily_acceptance/candidate.rs` (PT-0019) | Candidate completeness, whole-file digest/coverage, header-fact vs measured usable-context/fit separation, P0-P4 evidence presence, and mandatory same-cell GPU P5.2 primary gating (D-LI-06 GPU-only; `BLOCKED` -> `NOT_RUN`) covered in `tests/daily_acceptance.rs` (`evidence/pt0019-daily-acceptance.md`); live Qwen4 35B-A3B and GPU P5.2 primary cells remain `NOT_RUN` pending independent review and authorized hardware windows. |

### Requirement: Quality, tool and error gates are observed, not inferred
<!-- id: product-release-05 -->

The release gate SHALL compare tokens and logits against an independent oracle at fixed prompts and seeds, SHALL observe a structured tool call and its stop token, and SHALL exercise malformed input, context overflow, missing sidecar and backend failure. A template or header SHALL NOT count as tool compliance.
#### Scenario: Gate outputs observed
- **WHEN** quality, tool and error cases produce recorded outputs within a stated tolerance
- **THEN** those cells may pass, subject to the remaining release gates
#### Scenario: Unobserved or failed case
- **WHEN** a quality, tool or error case is skipped, inferred, or outside its stated tolerance
- **THEN** the release gate fails or stays NOT_RUN and no daily-use claim is made

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-05 | PARTIAL | `src/daily_acceptance.rs`, `src/daily_acceptance/quality.rs` (PT-0019) | Independent-oracle token/logit parity at context floor and ceiling with real `Stop::Eos`, observed structured tool-call parse/args/stop-token check (rejecting template/header-only claims), and fail-closed error-boundary checks (`malformed_input`, `context_overflow`, `missing_sidecar`, `backend_failure`, zero CPU substitution) covered in `tests/daily_acceptance.rs` (`evidence/pt0019-daily-acceptance.md`); live owned-model runs stay `NOT_RUN`. |

### Requirement: Sustained performance is measured against declared baselines
<!-- id: product-release-06 -->

The release gate SHALL declare baselines, methodology, cold/warm state and percentile set before measurement, and SHALL report prefill, time to first token and actual decoded-token rate over a sustained run at the declared context. Requested maximum tokens SHALL NOT be used as the decode count.
#### Scenario: Measured sustained run
- **WHEN** a sustained run reports declared percentiles and actual predicted tokens for the pinned candidate and configuration
- **THEN** the performance cell is eligible to pass on that exact cell
#### Scenario: Projected or non-comparable result
- **WHEN** a performance result is projected from headers, a sparse carrier, a different configuration or a single warm sample
- **THEN** it is non-comparative and the performance gate stays open

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-06 | PARTIAL | `src/daily_acceptance.rs`, `src/daily_acceptance/performance.rs` (PT-0019) | Predeclared baseline/methodology/thermal/percentile enforcement, actual-predicted-token decode rate (refusing requested `max_tokens` and projected/sparse/single-warm runs), measured-counter per-tier pre-allocation envelope admission, and conjunction verdict covered in `tests/daily_acceptance.rs` (`evidence/pt0019-daily-acceptance.md`); live sustained GPU runs stay `NOT_RUN`. |

### Requirement: Packaging and operator controls are tested as shipped
<!-- id: product-release-07 -->

The release package SHALL pin the runtime and model identity, run offline without download, and exercise model selection, start/stop, status, fit/reject and logs. Restart and rollback SHALL preserve the prior package and SHALL NOT silently substitute another model or backend.
#### Scenario: Packaged controls work and roll back
- **WHEN** the packaged build is installed, exercised through each operator control, restarted and rolled back
- **THEN** status and logs match observed state and the prior package remains usable
#### Scenario: Control or rollback failure
- **WHEN** a control is untested, a restart loses state, or rollback selects a different model or backend
- **THEN** the release gate fails and the package is not released

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-07 | PARTIAL | `src/release_assembly.rs`, `src/release_assembly/candidate.rs`, `src/release_assembly/manifest.rs`, `src/release_assembly/controller.rs`, `src/release_assembly/pin_verify.rs` (PT-0018) | Pinned Qwen4 35B-A3B header-fact separation, P0-P5/P5.2 NOT_RUN ledger enforcement (D-LI-06 GPU-only), and offline packaged operator controls (install/select/start/stop/status/logs/fit-reject/restart/rollback and silent-substitution refusal) covered in `tests/release_assembly.rs` (`evidence/pt0018-release-assembly.md`); real owned-artifact inspection, real P5/P5.2 GPU primary qualification, and live packaged host execution stay NOT_RUN pending independent review and authorized hardware windows. |

### Requirement: The engine installs as a versioned binary with one managed service
<!-- id: product-release-08 -->
The engine SHALL install as a versioned binary with one managed user service for a configured model, port and device. The installer SHALL be idempotent, SHALL keep the previous version until the new one passes its checks, and SHALL never require a reboot or a driver change. The service SHALL own the listener, refuse missing configuration and leave no stale process.
#### Scenario: Install and start
- **WHEN** the installer runs with a model, tokenizer, port and device
- **THEN** the binary is linked on the user path, the user service is enabled, and the configured endpoint answers on the configured port

#### Scenario: A stale process cannot hold the port
- **WHEN** an engine process from an earlier run is still bound to the port
- **THEN** the service stops it before starting, or refuses with a named error, and no second listener starts

#### Scenario: Missing configuration is refused
- **WHEN** the model path, tokenizer or port is missing or invalid
- **THEN** the service does not start and names the missing setting, rather than starting on a default

#### Scenario: Upgrade keeps the previous version
- **WHEN** a new version is installed over an older one
- **THEN** both versions remain in the prefix until the new service passes its check, and a failed check restores the previous link

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-08 | PARTIAL | `scripts/install-engine.sh`, `scripts/rustilio-engine.service.in` | `tests/test_installer.py` `test_install_lays_down_binary_link_config_and_unit`, `test_a_second_run_keeps_the_operators_config`, `test_a_missing_binary_is_refused` and `test_the_service_is_optional_for_a_file_only_install` |

### Requirement: The loopback settings surface is complete, validated and persistent
<!-- id: product-release-09 -->
The engine SHALL serve a loopback-only web settings surface that lists every operator setting with its effective value and provenance, SHALL validate changes with the settings-file rules, and SHALL persist accepted changes atomically so a restart applies exactly the saved configuration. The surface SHALL NOT expose the listener beyond loopback or change inference behavior.

#### Scenario: The settings page shows effective values
- **WHEN** an operator opens the settings page from the loopback listener
- **THEN** every setting shows its effective value and whether it came from the file, an environment override or a default

#### Scenario: A valid change is persisted atomically
- **WHEN** an operator submits valid settings
- **THEN** the settings file is replaced atomically and the response names the restart required to apply it

#### Scenario: An invalid or foreign request changes nothing
- **WHEN** a submitted value is invalid or the request carries a foreign Host or Origin
- **THEN** the request is refused with a named error and the previous settings file is unchanged

#### Scenario: A restart applies the saved configuration
- **WHEN** the service restarts after a saved change
- **THEN** the listener uses the saved values and automatic kernel tuning does not rewrite explicit settings

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-release-09 | PARTIAL | `src/local_chat_api/settings_ui.rs` | `tests/local_chat_api_settings_ui.rs` `settings_page_reads_validates_and_persists_without_touching_inference` |
