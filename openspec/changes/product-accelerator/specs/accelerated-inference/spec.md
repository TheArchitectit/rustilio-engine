
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Backends are explicitly selected and each is qualified on its own cell
<!-- id: product-accelerator-09 -->

Product inference SHALL run only on a qualified GPU backend over open GGUF; the CPU is a test-phase oracle only and SHALL NOT be a product backend, serving path or fallback, while RAM/SSD staging is allowed. The engine SHALL expose one runtime contract every accelerator backend implements, select a backend only from an explicit request or build feature, and return an error rather than silently run on another backend, device or driver.

#### Scenario: Failure — accelerator unavailable
- **WHEN** the requested accelerator cannot be built, initialized or executed
- **THEN** the request fails with a backend error and no CPU, second device or alternate-driver result is substituted

#### Scenario: Failure — no qualified GPU backend
- **WHEN** a product inference request has no qualified GPU backend, or only a CPU-only build is available
- **THEN** the request fails closed with a backend error and no CPU output is served

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-09 | RECORD | `openspec/changes/product-accelerator/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Each backend is qualified on its own cell with no substitute
<!-- id: product-accelerator-01 -->

Every backend SHALL be qualified on its own cell with no cross-credit (D-REV-3), and no success, parity or quality claim SHALL rest on a substitute or a double (D-REV-2). The driver lane is not interchangeable with stock: a current same-cell nvdriver PASS is an additional hard requirement of every P5 qualification and never replaces the stock controls (D-REV-4). The same-cell P5.2 primary qualification is mandatory before P6.1 (D-LI-06 resolved).

#### Scenario: Normal — explicit accelerator request
- **WHEN** a request names the accelerator backend and the qualified device is available
- **THEN** the result is produced by that backend and reports the backend and device identity used

#### Scenario: Failure — cross-credit or substitute offered
- **WHEN** a claim cites another cell's backend qualification, a double, or a CPU result as this cell's qualification
- **THEN** the row is FAIL or NOT_RUN and no cross-credit is recorded

### Requirement: Real-model device parity precedes any acceleration claim
<!-- id: product-accelerator-10 -->

An accelerator SHALL be described as supporting a model only after that model's real prefill and decode produce matching output on the qualified device. A repeat run of the same artifact on the same cell SHALL produce exact deterministic token streams, the same stops and EOS.

#### Scenario: Normal — real-model parity
- **WHEN** a declared owned model runs prefill and decode on the qualified device
- **THEN** its token streams, stops, EOS and finite teacher-forced logits match the same-artifact CPU reference within the predeclared tolerance recorded in the ledger, and the result names model, quant, device and revision

#### Scenario: Normal — same-artifact repeat is deterministic
- **WHEN** the same artifact runs again on the same cell
- **THEN** its token streams, stops and EOS are exactly deterministic

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-10 | RECORD | `tests/calibration_parity.rs` (the calibration harness) | `tests/calibration_parity.rs` `the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance`, `the_quantized_path_tracks_the_reference_within_the_engine_parity_class` and `the_pinned_reference_reproduces_from_the_artifact` - the device leg is NOT_RUN because no same-cell device run exists |

### Requirement: Device parity is judged within a predeclared tolerance
<!-- id: product-accelerator-02 -->

A CPU-versus-device comparison SHALL match the CPU reference's token streams, stops and EOS and finite teacher-forced logits within a tolerance declared before the run and recorded in the parity ledger; where no approved tolerance exists the parity row SHALL be NOT_RUN with `BLOCKED: architect input (see evidence-governance-addenda)`, and a tolerance SHALL NOT be invented.

#### Scenario: Missing tolerance — parity is not run
- **WHEN** no approved tolerance exists for a CPU-versus-device comparison
- **THEN** the parity row is NOT_RUN with `BLOCKED: architect input (see evidence-governance-addenda)` and no tolerance is invented

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-02 | PARTIAL | `tests/calibration_parity.rs` (the calibration harness), `openspec/changes/product-accelerator/design.md` | `tests/calibration_parity.rs` `the_class_bound_is_a_fraction_of_the_reference_peak`, `a_pair_exactly_at_the_bound_passes_and_one_step_past_it_fails`, `a_moved_argmax_fails_the_class` and `a_degenerate_class_never_passes` (the bound is predeclared and the comparison fails past it); the device half is NOT_RUN because no same-cell device run exists |

### Requirement: File-header metadata is not proof of completeness
<!-- id: product-accelerator-03 -->

File-header metadata SHALL NOT count as proof of completeness, fit, pairing or usable context.

#### Scenario: Failure — header-only or partial evidence
- **WHEN** the only evidence is header metadata, a partial-file read or a fixture-only run
- **THEN** the model path is NOT_RUN with a blocker, owner and expiry and is not described as accelerated

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-03 | PARTIAL | `src/artifact/mod.rs`, `src/artifact/gguf.rs` | `tests/artifact_lifecycle.rs` `a_complete_set_records_whole_file_evidence_only_when_every_shard_is_digested`, `candidate_labelling_reads_a_bounded_prefix_without_a_digest` and `a_label_no_tensor_matches_is_reported_as_misleading` (a bounded-prefix read or a header label is never completeness evidence) |

### Requirement: Device-parity gate results use the tri-state vocabulary
<!-- id: product-accelerator-04 -->

The gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry.

#### Scenario: Missing tolerance — parity is not run
- **WHEN** no approved tolerance exists for a CPU-versus-device comparison
- **THEN** the parity row is NOT_RUN with `BLOCKED: architect input (see evidence-governance-addenda)` and no tolerance is invented

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-04 | PARTIAL | `scripts/run-aiggp-gates.sh` | `tests/test_gate_wiring.py` `test_every_gate_report_matches_the_uniform_contract` (every gate line is OK, FAIL or NOT_RUN with its count); the package's own device rows are NOT_RUN |

### Requirement: Accelerator data transfer is measured for each cell
<!-- id: product-accelerator-11 -->

A transfer result SHALL record host-to-device and device-to-host bytes, operation counts, elapsed time, achieved bandwidth and run-to-run variance for the declared cell; it SHALL NOT substitute vendor peak bandwidth or an unmeasured estimate.

#### Scenario: Normal — measured transfer
- **WHEN** transfer is measured on the qualified cell
- **THEN** the result reports bytes, counts, achieved bandwidth and variance with the command and revision

#### Scenario: Failure — estimate offered as measurement
- **WHEN** a document reports only vendor peak or an unmeasured estimate
- **THEN** it is labelled inferred or unverified and is not a measured transfer result

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-11 | RECORD | `openspec/changes/product-accelerator/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Multi-device split requires an explicit plan and rollback
<!-- id: product-accelerator-12 -->

Any multi-device execution SHALL be preceded by a written split plan naming the placement, peer-access assumptions, failure handling and a rollback to the single-device or CPU reference path; the engine SHALL fail closed rather than silently change placement.

#### Scenario: Normal — split plan declared
- **WHEN** a multi-device run is proposed
- **THEN** its plan and rollback are recorded before execution and the run reports the placement used

#### Scenario: Failure — split unavailable or failing
- **WHEN** the planned split cannot be established or a device fails mid-run
- **THEN** the run stops with a placement error and the declared rollback is followed explicitly, not by silent fallback

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-12 | PARTIAL | `src/split_plan.rs`, `src/split_plan/session.rs`, `src/split_plan/boundaries.rs`, `tests/split_plan.rs`, `openspec/changes/product-accelerator/evidence/pt0017-split-plan.md` | NOT_RUN - written split-plan, fail-closed validation, explicit single-device rollback (CPU oracle barred as product fallback), and TK-0078 track/pack boundary guards are implemented and verified off-device in `tests/split_plan.rs`; multi-device execution remains `NOT_RUN` (TK-0077) with named blocker, owner, and expiry in `openspec/changes/product-accelerator/evidence/pt0017-split-plan.md` until single-device P5.2a parity and transfer evidence exist. |

### Requirement: Gate dispositions and model-status notes use separate vocabularies
<!-- id: product-accelerator-13 -->

A gate result SHALL be PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry. A note about a model or plan that has no passing observed run yet SHALL use the separate non-gate label BEHAVIOR-PENDING, which SHALL NOT be recorded as a gate value or as an evidence class. Evidence classes SHALL remain measured, inspected, inferred or unverified (p5-nv-03; O-REV-4).

#### Scenario: Normal — pending model
- **WHEN** a model has no passing whole-file device run yet
- **THEN** its gate row is NOT_RUN with a blocker, owner and expiry, and any narrative note calls it BEHAVIOR-PENDING

#### Scenario: Failure — label used as a gate value
- **WHEN** BEHAVIOR-PENDING is entered in a gate-result field or used as an evidence class
- **THEN** it is rejected and the row is recorded as NOT_RUN

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-13 | RECORD | `openspec/changes/product-accelerator/evidence/pt0015-calibration-parity.md` | NOT_RUN - the calibration-parity evidence keeps the primary model Qwen4 35B-A3B BEHAVIOR-PENDING (a non-gate label, never a gate value or an evidence class) and records the device gate row NOT_RUN with a named blocker, owner and expiry; no passing whole-file device run exists. |

### Requirement: Batched prefill for the served dense graph
<!-- id: product-accelerator-18 -->
The served dense graph SHALL evaluate prompt tokens in batched passes rather than one full forward per token, and the batched path SHALL reproduce the token-at-a-time reference token streams and logits within a tolerance declared before the run, with first-token latency measured at several prompt lengths.

#### Scenario: Batched parity
- **WHEN** the batched prefill and the token-at-a-time reference run the same pinned prompt
- **THEN** both produce the declared greedy token stream, stops and EOS, and finite teacher-forced logits within the predeclared tolerance; any mismatch is FAIL

#### Scenario: Single-token control
- **WHEN** the prompt contains only the separately scored last token
- **THEN** the gate checks repeatability without a batched prefix and records any mismatch as FAIL without attributing it to a batch kernel

#### Scenario: Incomplete comparison
- **WHEN** either path fails parity, a required length is absent or source verification fails
- **THEN** the original result is retained and no comparative speed claim is accepted

#### Scenario: Measured scaling
- **WHEN** first-token latency is measured at 0.5k, 1k and 2k prompt tokens before and after the batched path
- **THEN** the before/after scaling is recorded with the exact commands, and no throughput or quality claim goes beyond the measurement

#### Scenario: Unchanged guards
- **WHEN** the prompt is empty, over the context, or carries an out-of-vocabulary token
- **THEN** the refusal is identical to the token-at-a-time path

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-18 | NOT_RUN | `src/packed_operators.rs` (`Projection::apply_batch`, `GatedDeltaSession::step_batch`, `AttentionSession::step_batch`) reads each weight tile once per prompt block and reduces it against every position; `src/packed_decoder.rs` (`DenseFfn::forward_batch`, `DecoderBlockSession::prefill_batch`, `BaseDecoderSession::prefill_batch`) drives the base graph layer-major over the block; `src/packed_generate.rs` routes `ModelSession::prefill` to `Qwen35GenerationSession::prefill_batched` and keeps `prefill_reference` as the token-at-a-time reference. | NOT_RUN - `tests/prefill_batched_parity.rs` was compiled and executed on the pinned Q6_K artifact and its runs are recorded in `openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md`: the CPU-oracle parity rows at 28 and 700 prompt tokens (the latter past PREFILL_CHUNK), the tile/tail matrix at 1, 8/9/10 and 512/513/514 on both the device cell and the CPU oracle with exact cross-path equality at zero tolerance measured on the device cell, the guards, the device kernel controls `packed_q6k_rows_match_the_cpu_reference` (within 1e-4 of the CPU reference) and `packed_q6k_split_reduction_is_repeatable` (exact equality at zero tolerance), and the fresh/reused both-orders control `session_reuse_and_order_leave_each_path_unchanged`, at f9b5d7836f1a6804ab6fbe5145078a2d76a972d2, 6bbbc2069692524be5ea3b1d35224c8547cb56ef, 84ff196897101467c9f895f8e1ee893cd01cbea9 and c0c88094a10b4f38c577908ebaf624531c52ac41. Does NOT cover, and is why this row stays NOT_RUN: `tests/prefill_scaling.rs` (the 4.1 profiling baseline: per-token CPU/GPU split, weight traffic, launch counts, first-token latency at 0.5k, 1k and 2k) is NOT_RUN, and the 4.4 served before/after measurement is NOT_RUN. |

### Requirement: Batched-prefill device kernels
<!-- id: product-accelerator-19 -->
The batched prefill device path SHALL read file-backed Q6_K projections in full tiles bounded by the row-element limit, SHALL pool its CUDA scratch memory across the batch, and SHALL keep the on-device Q8_K activation quantization deterministic and equal to the host reference within the tolerance declared before the run.

#### Scenario: Full-tile projection reads
- **WHEN** a packed tile's file-backed Q6_K projection rows fit within the row-element limit
- **THEN** the device path reads the full tile and produces the same values as the per-row reference; a partial or reordered read is FAIL

#### Scenario: Deterministic device quantization
- **WHEN** the on-device Q8_K activation quantization runs twice over the same input and against the host reference
- **THEN** the two runs are bit-identical and both match the host reference within the predeclared tolerance; the determinism control is the gate, and a relaxed threshold is not evidence

#### Scenario: Unchanged off-device default
- **WHEN** the build has no device and the tests run on the default check path
- **THEN** every device test stays ignored with its reason and no device test is required for the suite to pass

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-19 | NOT_RUN | NOT_RUN | NOT_RUN - registered for PT-0027; the kernel follow-up (full-tile reads, scratch pooling, on-device Q8_K) lands through that partition |

### Requirement: Served prefill is measurable with counters and a reference arm
<!-- id: product-accelerator-20 -->
The engine SHALL expose opt-in profiling counters for device calls and bytes, and the served path SHALL support a reference prefill arm selected explicitly and refused on any other value. Counters and the arm SHALL change no default output.

#### Scenario: Counters are opt-in
- **WHEN** the profiling feature is not enabled
- **THEN** no counter is collected and output is identical to the build without the feature

#### Scenario: Reference arm is explicit
- **WHEN** the served arm variable names the reference or the batched arm
- **THEN** the session uses the named arm and reports it; any other value is refused, never defaulted

#### Scenario: Entry-point parity
- **WHEN** both arms run the same pinned prompt
- **THEN** each arm matches its own entry point within the declared tolerance and the same greedy id

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-20 | PARTIAL | `src/local_chat_api/served.rs`, `src/packed_generate.rs`, `src/qwen35_head.rs` | `tests/served_reference_arm.rs` `the_reference_arm_runs_the_entry_point_it_names`, `the_batched_arm_runs_the_entry_point_it_names` and `one_arm_is_bitwise_stable_across_selections`, plus `tests/prefill_scaling.rs` `the_profile_row_keeps_its_keys_and_is_absent_when_counters_are_off` |

### Requirement: A second graph runs the all-expert Bienenelfe layout on the device
<!-- id: product-accelerator-21 -->
The engine SHALL run the open `bienenelfe1` GGUF layout through the same runtime contract as the dense graph and SHALL refuse a file whose architecture or pinned counts differ from that layout before any tensor is read.
The layout has mixed quantization types in one layer, 384 routed experts with 6 used per token plus 1 shared, an unnormalized router, a 513-token sliding window on four of every five layers, and a second post-FFN normalization.
#### Scenario: Pinned layout is recognized
- **WHEN** the pinned file is opened by size and digest
- **THEN** the adapter binds its architecture, layer, head, window and expert counts and every later read is checked against them

#### Scenario: Mixed types inside one layer
- **WHEN** a layer stores its value projection at one quantization type and the next layer at another
- **THEN** each tensor is decoded by its own stored type and no layer is read with a single assumed type

#### Scenario: Routing selects six plus the shared expert
- **WHEN** a token is scored by one layer
- **THEN** exactly six routed experts and the shared expert contribute, with the router weights applied as stored and unnormalized

#### Scenario: Sliding window with periodic full attention
- **WHEN** a layer past the window length is scored
- **THEN** the four-of-five sliding layers see only the window, every fifth layer sees the whole context, and the cache for each is kept separately

#### Scenario: A different layout is refused
- **WHEN** a file with another architecture or a mismatching count is named
- **THEN** the adapter refuses before any tensor is read and names the mismatch

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-21 | PARTIAL | `src/bienenelfe.rs` | `tests/bienenelfe_layout.rs` `the_pinned_layout_is_recognized`, `a_different_layout_is_refused_before_any_tensor_is_read`, `every_layer_tensor_is_pinned_including_the_shared_expert_down`, `routing_follows_the_reference_rule` and `the_sliding_window_keeps_only_its_window` on the CPU oracle; the device leg is NOT_RUN |

### Requirement: Served inference performance improves on the measured laptop cell
<!-- id: product-accelerator-22 -->
The served engine SHALL be optimized against measured prefill and decode on the declared laptop cell. Each change SHALL be kept only when the same-cell measurement improves beyond run variance and the correctness suites pass. The work SHALL record the baseline, bottleneck evidence, each change and its before/after numbers, and SHALL NOT claim product qualification or a comparison against another engine.

#### Scenario: The baseline is measured
- **WHEN** the served path is profiled on the laptop cell
- **THEN** prefill and decode are reported separately with counters and the bottleneck evidence is recorded

#### Scenario: An optimization is kept
- **WHEN** a change improves the same-cell measurement beyond run variance
- **THEN** the correctness suites pass and the before/after numbers are recorded

#### Scenario: An optimization is reverted
- **WHEN** a change does not improve the measurement or regresses a correctness suite
- **THEN** the change is reverted and the negative result is recorded

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-22 | PARTIAL | registered follow-up; lands through PT-0043 | NOT_RUN until PT-0043's evidence is reviewed |

### Requirement: A quantizing engine path is judged under a declared engine-parity class
<!-- id: product-accelerator-23 -->
<<<<<<< HEAD
Where the engine quantizes activations or the key/value cache, parity SHALL be judged under a declared engine-parity class: the same greedy stream and argmax, and every value within the measured bound of the reference peak. The exact-F32 comparison SHALL stay its own stricter row and SHALL NOT be widened. Both rows SHALL use the same pinned reference, whose digests SHALL record the identity that produced them.

#### Scenario: The bound is the measurement
- **WHEN** the class bound is declared
- **THEN** it is the measured maximum of the quantized class as a fraction of the reference peak and is not a rounder number
=======
Quantized paths SHALL be judged under a declared ENGINE-PARITY class: equal greedy token stream and argmax per compared position, each value inside the measured maximum bound of its reference peak, never rounded. Exact-F32 SHALL keep its stricter predeclared-pair row, never widened, replaced or removed. Both rows SHALL use one pinned reference. The anchor SHALL record toolchain and libm identity so a foreign host reports not run, not pass or model failure.
>>>>>>> origin/main

#### Scenario: The quantized path passes its class
- **WHEN** the engine runs the pinned case with quantized activations and a quantized key/value cache
- **THEN** the row passes only if the token stream and every compared argmax are equal and every value is inside the class bound of its reference peak

#### Scenario: A rounder number is not the bound
- **WHEN** a quantized class bound is declared for the pinned case before the run
- **THEN** the bound is the measured maximum over the compared positions of that quantized class and a rounder number never substitutes for it

#### Scenario: A moved token still fails
- **WHEN** a change moves a token or an argmax while staying inside the class bound
- **THEN** the class row fails and the moved position is named

#### Scenario: The strict row is unchanged
- **WHEN** the exact-F32 path is compared with the reference
- **THEN** it is judged under the predeclared absolute and relative pair and the class bound is never applied to it

#### Scenario: The anchor is not portable
<<<<<<< HEAD
- **WHEN** the oracle runs on a host whose recorded identity differs and its logit digest differs
- **THEN** the anchor is reported not run with both identities, never a pass and never a model failure
=======
- **WHEN** the oracle runs on a host whose toolchain and libm identity differ from the one recorded beside the digest and its logit digest differs
- **THEN** the digest anchor is reported not run with both identities, never a pass and never a model failure, and the class rows still run
>>>>>>> origin/main

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-accelerator-23 | PARTIAL | `scripts/wc03-calibration-corpus.py`, `tests/calibration_parity.rs` | `tests/calibration_parity.rs` `the_quantized_path_tracks_the_reference_within_the_engine_parity_class` (the engine-parity class is declared and checked); no quantizing-engine device run exists, so the engine leg is NOT_RUN |
