## ADDED Requirements

### Requirement: Validate the complete FP32 pipeline layout
<!-- id: session-resident-activations-01 -->

The backend SHALL prepare only a validated pipeline with an initial linear step, compatible linear widths, and an original-input addition only at its original width.

#### Scenario: Inconsistent internal width
- **WHEN** a later matrix expects a different width or a skip-add cannot match the original width
- **THEN** layout construction fails before any backend sees the plan

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| session-resident-activations-01 | PARTIAL | `src/pipeline.rs` | `tests/pipeline.rs` `rejects_invalid_layouts_before_any_backend_call`, `shape_changing_skip_pipeline_matches_exact_independent_values`, `execution_error_stops_the_workspace_without_poisoning_the_weights` and `prepared_cpu_logits_match_independent_fixture_reference_for_all_tokens` |

### Requirement: Keep intermediate CUDA activations in the request workspace
<!-- id: session-resident-activations-02 -->

A prepared CUDA pipeline SHALL keep weights on the device and SHALL allocate private input and layer buffers once per request. A successful evaluation SHALL upload the request input, execute all layers on one stream, and read only the final output.

#### Scenario: Interleaved requests
- **WHEN** two workspaces from the same pipeline execute A, B and A again on one device
- **THEN** each returns its own result within the parity bound and matches an analytic oracle

#### Scenario: Invalid input or device error
- **WHEN** input width is wrong
- **THEN** report a shape error before execution and preserve workspace usability
- **WHEN** CUDA reports an execution error
- **THEN** fail the evaluation without CPU fallback and do not reuse that workspace

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| session-resident-activations-02 | PARTIAL | `src/cuda.rs` | NOT_RUN - no spec marker cites this id; the package suites exist but are not bound to it, and no executed verification is recorded at this head. The CUDA request workspace (allocation, transfers, synchronization, failed-workspace refusal) is `src/cuda.rs`; the CPU-checked analog of the request-owned workspace is `src/pipeline.rs`. Bound 2026-12-27. |

### Requirement: Preserve fixture generation and separate hardware evidence
<!-- id: session-resident-activations-03 -->

All three prepared fixtures SHALL use the existing shared greedy runtime and retain their CPU token and logit behavior. A CUDA launch SHALL only be recorded as verified after the explicit hardware gate succeeds on an approved GPU.

#### Scenario: Known fixture requests
- **WHEN** each fixture is exercised with the published prompts
- **THEN** prepared outputs match known token sequences, including the contextual-prefix distinction

#### Scenario: Offline CUDA tooling only
- **WHEN** PTX compilation or assembly passes without a successful device run
- **THEN** label the result compilation only and retain hardware validation as a blocker

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| session-resident-activations-03 | PARTIAL | `src/fixtures.rs` | NOT_RUN - no spec marker cites this id; the package suites exist but are not bound to it, and no executed verification is recorded at this head. The three prepared fixtures live in `src/fixtures.rs`; the compilation-only labeling is a process rule and hardware validation remains a blocker. Bound 2026-12-27. |
