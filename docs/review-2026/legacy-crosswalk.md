# Legacy crosswalk — the 41 legacy OpenSpec packages at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`

**Baseline:** immutable commit `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`,
"Wire the AIGGP gate overlay and register the size policy"). The next commit
(`258b785db9ba3a2cedd95996c3157655021e5675`, "Add precommit review snapshots with verified HEAD distinctions") is
snapshot reports only, so every legacy fact below is read from `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` with
read-only `git show` / `ls-tree` / `grep`.

**Scope of this document:** documentation and planning only. It maps the 41
legacy change packages and their 71 requirements and 125 scenarios onto the
proposed target parent `local-inference-2026` and its 14 child paths. It is not
sign-off, not a re-validation run, and not a release claim. No package is closed
here; every row names what must be re-earned.

**Proposed target map (none of these paths exist at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`):**

| Child | Purpose |
| --- | --- |
| `openspec/changes/local-inference-2026/` | parent, proposed |
| `P0 product-evidence/.1 baseline-ledger` | pinned baseline and package inventory |
| `P0 product-evidence/.2 gate-integrity` | claim/scoping and gate honesty |
| `P1 product-core/.1 artifact-lifecycle` | pinned artifact identity, checked ingest, verification |
| `P1 product-core/.2 graph-state` | immutable model vs request state, operator capability matching, independent CPU oracle, transaction/rollback, two graph contracts (primary hybrid plus a contrast graph) |
| `P2 product-loopback/.1 text-contract` | chat framing and token-aware text |
| `P2 product-loopback/.2 request-lifecycle` | local API, SSE, SDK interop, message lifecycle |
| `P3 product-measurement/.1 matched-benchmark` | matched benchmark cells |
| `P3 product-measurement/.2 resource-accounting` | memory/resource accounting |
| `P4 product-efficiency/.1 packed-operators` | packed decoded operators across model families |
| `P4 product-efficiency/.2 residency-policy` | workspace/resident/file-backed residency |
| `P5 product-accelerator/.1 device-qualification` | driver/device selection and qualification |
| `P5 product-accelerator/.2 accelerated-inference` | toolkit/driver accelerated path |
| `P6 product-release/.1 release-readiness` | release gates |
| `P6 product-release/.2 expansion-qualification` | additional families/devices |

**Evidence vocabulary used in every row and crosswalk entry:**

- **measured historically** — a recorded run exists in a `docs/qa/` note, read
  as a document; not re-executed for this review.
- **inspected** — a source file, test, oracle or spec was read at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`;
  existence and shape are true, behaviour is not asserted.
- **derived** — a mapping or count inferred from file names/headings; reproducible
  with the commands in *Method*.
- **unverified** — no local proof exists; the falsification below has not run.
- **blocked** — needs hardware, a CI lane, an owner decision or an external host.

**Method (read-only, reproducible):**

```
git ls-tree --name-only 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 openspec/changes/           # 41 packages
git ls-tree -r --name-only 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 | grep '/spec\.md$'      # 42 specs
git grep -hE '^### Requirement:' 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 -- 'openspec/changes/*/specs/*/spec.md' | wc -l   # 71
git grep -hE '^#### Scenario:' 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 -- 'openspec/changes/*/specs/*/spec.md' | wc -l    # 125
git show 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5:<pkg>/tasks.md                             # checkbox counts
```

**Reconciled counts at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (derived):**

- 41 legacy packages, 42 spec files, 71 requirements, 125 scenarios.
- 221 task checkboxes: 140 checked, 81 open.
- 34 historical sprint briefs across 28 packages, plus 1 capability index
  (`openspec/sprints/capabilities/alternate-driver-support.md`).
- 1 traceability gate at `advisory` (`openspec/gate-config.json`).
- Only `alternate-driver-support` has a `sprint-plan.md` and a capability index.

---

## 1. Package inventory and target mapping (41 rows)

Columns: **Reqs/Scen** = requirement/scenario headings in the package's spec
files; **Tasks** = checked/open (total) from `tasks.md`; **Tr** = `traceability.md`
present; **Plan** = `sprint-plan.md` present; **Brief** = sprint briefs present.
"absent" marks a legacy gap, not a defect to hide. Target is one precise child.
The hold is a concrete next verification, always re-run at the new head; a
historical check is never a release claim.

### 1.1 Cross-cutting evidence, accelerator and artifact rows (5)

| # | Package | Reqs/Scen | Tasks | Tr | Plan | Brief | Target | Carry-forward verification / hold |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | [alternate-driver-support](../../openspec/changes/alternate-driver-support/) | 12/16 (2 specs) | 8/29 (37) | yes | yes | 6 | Independent alternate-driver self-authorized; P5.1a uses only stock-device evidence | Re-run `tests/driver.rs` (16 unit cases), `tests/driver_lane_policy.rs`, `tests/cli.rs cuda_is_explicitly_unavailable_in_cpu_only_build`. `drv-lane-01/03/05` stay `NOT_RUN` (dispositions name D-4/D-5). Hold: no driver install/load, no host claim, no promotion until a recorded D-5 and a real pre-provisioned host. |
| 2 | [nvrtc-generation-selection](../../openspec/changes/nvrtc-generation-selection/) | 4/4 | 0/7 (7) | absent | absent | absent | P5.2 accelerated-inference | Unit tests exist in `src/nvrtc_compat/mod.rs` (`parses_versioned_library_names`, `override_stays_first_while_discovered_sort_newest`, `dedup_collapses_aliased_paths_to_first_spelling`, `failure_report_names_every_candidate_blocker`) even though all 7 boxes are open. Re-run those and `check-cuda` on a device. Hold: record the exact toolkit/driver cell; all-generation failure must exit non-zero with no CPU fallback. |
| 3 | [strata-parity-baseline](../../openspec/changes/strata-parity-baseline/) | 2/4 | 2/4 (6) | yes | absent | 1 | P0.1 baseline-ledger | Re-read `docs/parity/strata-v0.2.38.md` and `docs/parity/upstream-packages-v0.2.38.tsv`; resolve the reference catalog/pack row per track. Hold: a package row is inventory, never device parity; no live NVIDIA/API/perf claim from the inventory. |
| 4 | [session-resident-activations](../../openspec/changes/session-resident-activations/) | 3/5 | 9/0 (9) | yes | absent | 2 | P4.2 residency-policy | Re-run `tests/pipeline.rs` (`rejects_invalid_layouts_before_any_backend_call`, `prepared_pipeline_owns_weights_not_the_source_or_plan`, `prepared_cpu_logits_match_independent_fixture_reference_for_all_tokens`) and `tests/resident.rs` (`one_prepared_model_reuses_weights_across_independent_requests`, `prepared_sessions_share_weights_but_not_token_state`). Hold: the device A/B/A check is a hardware gate, separate from the green CPU gates. |
| 5 | [smollm2-cpu](../../openspec/changes/smollm2-cpu/) | 2/4 | 4/2 (6) | yes | absent | 1 | P1.1 artifact-lifecycle | Re-run `tests/smollm2.rs` (`missing_checkpoint_fails_without_generation`, `true_checkpoint_same_runtime_full_vocab_and_isolation`) with `scripts/check-smollm2.sh` and `scripts/smollm2-oracle.py`. Hold: SmolLM2 weights are absent in the owned store; pin exact bytes if a checkpoint is used, and keep it a bring-up oracle, not a Strata model or release path. |

### 1.2 Inkling2 packed-operator rows (19)

All 19 map to `P4.1 packed-operators`. Each row's test and script exist at
`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; the hold is always "re-run the named test plus per-layer check on the
pinned external GGUF at the new head; do not restate the historical oracle as a
release claim." `acceptance` there is operator acceptance, not product quality.

| # | Package | Reqs/Scen | Tasks | Tr | Plan | Brief | Target | Carry-forward verification / hold |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 6 | [inkling2-coda-continuation](../../openspec/changes/inkling2-coda-continuation/) | 1/2 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_coda19.rs::packed_interior_coda_keeps_bank_and_adds_current_in_controlled_and_linked_visits` + `scripts/check-inkling2-coda19.sh` + `scripts/inkling2-coda19-oracle.py`. |
| 7 | [inkling2-coda-entry](../../openspec/changes/inkling2-coda-entry/) | 1/3 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_coda18.rs::actual_coda_entry_commits_only_after_every_stage_on_controlled_predecessors` + `scripts/check-inkling2-coda18.sh`. |
| 8 | [inkling2-coda-exit](../../openspec/changes/inkling2-coda-exit/) | 1/2 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_coda23.rs::final_global_q8_coda_uses_independent_query_key_value_depth_mixes` + `scripts/check-inkling2-coda23.sh`. |
| 9 | [inkling2-coda-head-link](../../openspec/changes/inkling2-coda-head-link/) | 1/3 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_coda_head_link.rs::six_coda_visits_and_full_head_commit_only_after_success` + `scripts/check-inkling2-coda-head.sh`. |
| 10 | [inkling2-coda-q8](../../openspec/changes/inkling2-coda-q8/) | 1/2 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_coda20.rs::first_q8_coda_layer_matches_independent_controlled_and_linked_reference` + `scripts/check-inkling2-coda20.sh`. |
| 11 | [inkling2-coda-tail-static](../../openspec/changes/inkling2-coda-tail-static/) | 1/2 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_coda_tail_static.rs::atomically_runs_the_last_two_static_q8_coda_visits` + `scripts/check-inkling2-coda-tail-static.sh`. |
| 12 | [inkling2-first-core-global](../../openspec/changes/inkling2-first-core-global/) | 1/2 | 3/1 (4) | absent | absent | absent | P4.1 | `tests/inkling2_core_global.rs::actual_first_core_global_visit_checks_three_queries_and_rolls_back_twelve_layers` + `scripts/check-inkling2-core-global.sh`. |
| 13 | [inkling2-first-core-static](../../openspec/changes/inkling2-first-core-static/) | 1/2 | 3/1 (4) | absent | absent | absent | P4.1 | `tests/inkling2_core_static.rs::actual_first_core_static_segment_uses_both_depth_queries_and_is_atomic` + `scripts/check-inkling2-core-static.sh`. |
| 14 | [inkling2-first-core-visit](../../openspec/changes/inkling2-first-core-visit/) | 1/2 | 4/0 (4) | absent | absent | absent | P4.1 | `tests/inkling2_first_core.rs::actual_first_core_visit_uses_new_depth_bank_and_rolls_back_all_seven_layers` + `scripts/check-inkling2-first-core.sh`. |
| 15 | [inkling2-first-pass-completion](../../openspec/changes/inkling2-first-pass-completion/) | 1/2 | 2/2 (4) | absent | absent | absent | P4.1 | `tests/inkling2_final_core_global.rs::actual_final_first_pass_global_visit_checks_four_entry_queries_and_rolls_back_eighteen_layers` + `scripts/check-inkling2-final-core-global.sh`. |
| 16 | [inkling2-first-swa](../../openspec/changes/inkling2-first-swa/) | 2/2 | 4/0 (4) | absent | absent | absent | P4.1 | `tests/inkling2_swa.rs::actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions` + `scripts/check-inkling2-swa.sh`. |
| 17 | [inkling2-full-output-head](../../openspec/changes/inkling2-full-output-head/) | 1/2 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_full_output_head.rs::every_actual_unpadded_inkling_cpu_score_matches_controlled_reference` + `scripts/check-inkling2-full-output-head.sh`. |
| 18 | [inkling2-global-prelude](../../openspec/changes/inkling2-global-prelude/) | 1/2 | 4/0 (4) | absent | absent | absent | P4.1 | `tests/inkling2_prelude.rs::actual_inkling2_complete_prelude_matches_global_dynamic_reference_and_retries` + `scripts/check-inkling2-global.sh`. |
| 19 | [inkling2-layer-zero](../../openspec/changes/inkling2-layer-zero/) | 2/2 | 4/0 (4) | absent | absent | absent | P4.1 | `tests/inkling2_layer_zero.rs::actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically` + `scripts/check-inkling2-layer.sh`. |
| 20 | [inkling2-packed-moe](../../openspec/changes/inkling2-packed-moe/) | 2/4 | 5/0 (5) | absent | absent | absent | P4.1 | `tests/inkling2.rs::real_inkling2_descriptors_and_layer_zero_packed_moe_match_oracle` and `nvfp4_descriptors_require_whole_blocks_and_stay_in_the_object` + `scripts/check-inkling2-moe.sh`. |
| 21 | [inkling2-repeat-entry-controller](../../openspec/changes/inkling2-repeat-entry-controller/) | 1/1 | 4/0 (4) | absent | absent | absent | P4.1 | `tests/inkling2_repeat_entry.rs::checked_repeat_entry_controllers_use_real_predecessor_banks_and_controlled_mlp_input` + `scripts/check-inkling2-repeat-entry.sh`. |
| 22 | [inkling2-sampled-output-head](../../openspec/changes/inkling2-sampled-output-head/) | 1/2 | 2/1 (3) | yes | absent | 1 | P4.1 | `tests/inkling2_output_head.rs::actual_inkling_cpu_output_depth_and_sampled_head_with_unpadded_bounds` + `scripts/check-inkling2-output-head.sh`. |
| 23 | [inkling2-second-core-block-boundary](../../openspec/changes/inkling2-second-core-block-boundary/) | 1/3 | 3/1 (4) | absent | absent | absent | P4.1 | `tests/inkling2_second_core_static.rs::actual_second_static_core_checks_new_boundary_bank_and_atomic_rollback` + `scripts/check-inkling2-second-core-static.sh`. |
| 24 | [inkling2-static-prelude](../../openspec/changes/inkling2-static-prelude/) | 2/2 | 4/0 (4) | absent | absent | absent | P4.1 | `tests/inkling2_static.rs::actual_inkling2_five_static_layers_match_the_independent_causal_stack` + `scripts/check-inkling2-static.sh`. |

### 1.3 Inkling2 tokenizer and text-contract rows (3)

| # | Package | Reqs/Scen | Tasks | Tr | Plan | Brief | Target | Carry-forward verification / hold |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 25 | [inkling2-raw-tokenizer](../../openspec/changes/inkling2-raw-tokenizer/) | 3/3 | 1/5 (6) | yes | absent | 1 | P1.1 artifact-lifecycle | `tests/inkling2_tokenizer.rs` (`refuses_unpinned_artifact_before_parsing`, `real_inkling_tokenizer_matches_strata`) + `scripts/check-inkling2-tokenizer.sh` + `scripts/inkling2-tokenizer-oracle.py`. Hold: pin the exact artifact bytes; implementation exists while 5 boxes are open — a checkbox lag, not evidence. |
| 26 | [inkling2-text-chat-prompt](../../openspec/changes/inkling2-text-chat-prompt/) | 3/5 | 4/3 (7) | yes | absent | 1 | P2.1 text-contract | `tests/inkling2_text_chat.rs::actual_text_chat_matches_independent_bytes_and_ids_and_protects_literal_segments` + `scripts/check-inkling2-text-chat.sh` + `scripts/inkling2-text-chat-oracle.py`. Hold: typed-content preservation is a RUSTILIO choice, not a parity case. |
| 27 | [inkling2-text-output-dialect](../../openspec/changes/inkling2-text-output-dialect/) | 2/6 | 4/3 (7) | yes | absent | 1 | P2.1 text-contract | `tests/inkling2_text_output.rs` (`actual_ids_match_independent_per_token_reasoning_content_and_stops`, `exact_ids_keep_boundary_safety_invariants_separate_from_parity`) + `scripts/check-inkling2-text-output.sh`. |

### 1.4 Qwen3.6 checkpoint / CPU-parity rows (9)

These prototype Qwen3.6-35B packages are bounded CPU oracle material. The owned hybrid is a different 27B set; these packages are not a release path and assume no acquisition.

| # | Package | Reqs/Scen | Tasks | Tr | Plan | Brief | Target | Carry-forward verification / hold |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 28 | [qwen36-attention-recurrence](../../openspec/changes/qwen36-attention-recurrence/) | 1/3 | 4/2 (6) | absent | absent | absent | P1.2 graph-state | `tests/gguf.rs::real_qwen36_stateful_mixers_match_independent_oracle` + `scripts/check-qwen36-operators.sh` + `scripts/qwen36-operators-oracle.py`. |
| 29 | [qwen36-chat-continuation](../../openspec/changes/qwen36-chat-continuation/) | 1/2 | 4/0 (4) | absent | absent | 1 | P1.2 graph-state | `tests/gguf.rs` `real_chat_feedback_shared_loop`, `real_chat_feedback_context_boundary`, `real_chat_feedback_full_logits` + `scripts/check-qwen36-chat-continuation.sh`. |
| 30 | [qwen36-decoder-block](../../openspec/changes/qwen36-decoder-block/) | 1/2 | 3/2 (5) | yes | absent | 1 | P1.2 graph-state | `tests/gguf.rs::real_qwen36_complete_first_block_matches_independent_oracle` + `scripts/check-qwen36-block.sh` + `scripts/qwen36-block-oracle.py`. |
| 31 | [qwen36-four-block-stack](../../openspec/changes/qwen36-four-block-stack/) | 1/2 | 4/2 (6) | yes | absent | 1 | P1.2 graph-state | `tests/gguf.rs::real_qwen36_four_block_stack_matches_independent_oracle` + `scripts/check-qwen36-stack.sh` + `scripts/qwen36-stack-oracle.py`. |
| 32 | [qwen36-gguf-foundation](../../openspec/changes/qwen36-gguf-foundation/) | 3/6 | 4/2 (6) | yes | absent | 1 | P1.1 artifact-lifecycle | `tests/gguf.rs` `bounded_index_checks_tensor_alignment_extents_and_types`, `row_limits_check_ranges_before_reading_and_reject_nonfinite`, `real_qwen36_all_descriptors_and_quant_rows_match_independent_oracle` + `scripts/check-qwen36-gguf.sh`. |
| 33 | [qwen36-greedy-generation](../../openspec/changes/qwen36-greedy-generation/) | 1/2 | 4/0 (4) | absent | absent | 1 | P1.2 graph-state | `tests/gguf.rs` `real_qwen36_raw_greedy_uses_shared_loop`, `real_qwen36_raw_greedy_stops_at_context`, `real_qwen36_raw_greedy_rolls_back` + `scripts/check-qwen36-greedy.sh`. |
| 34 | [qwen36-streamed-base](../../openspec/changes/qwen36-streamed-base/) | 1/2 | 4/1 (5) | yes | absent | 1 | P1.2 graph-state | `tests/gguf.rs::real_qwen36_full_base_decoder_matches_independent_oracle` + `scripts/check-qwen36-base.sh` + `scripts/qwen36-base-oracle.py`. |
| 35 | [qwen36-vocabulary-head](../../openspec/changes/qwen36-vocabulary-head/) | 1/2 | 4/1 (5) | yes | absent | 1 | P1.2 graph-state | `tests/gguf.rs::real_qwen36_language_head_matches_independent_vocabulary` + `scripts/check-qwen36-head.sh` + `scripts/qwen36-head-oracle.py`. |
| 36 | [qwen36-file-backed](../../openspec/changes/qwen36-file-backed/) | 1/2 | 3/2 (5) | yes | absent | 1 | P4.2 residency-policy | `tests/gguf.rs::real_qwen36_four_block_stack_file_backed_matches_independent_oracle` + `plan-qwen36` (index-only) + `scripts/check-qwen36-stack.sh`. Secondary accounting surface touches `P3.2`. |

### 1.5 Qwen3.6 loopback / text rows (5)

| # | Package | Reqs/Scen | Tasks | Tr | Plan | Brief | Target | Carry-forward verification / hold |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 37 | [qwen36-anthropic-local-messages](../../openspec/changes/qwen36-anthropic-local-messages/) | 1/2 | 3/1 (4) | absent | absent | 1 | P2.2 request-lifecycle | `tests/local_chat_api.rs` `anthropic_text_json_and_pure_count_use_the_same_typed_input`, `official_anthropic_sdk_reads_messages_count_and_failures` + `scripts/check-qwen36-local-anthropic.sh`. |
| 38 | [qwen36-local-chat-api](../../openspec/changes/qwen36-local-chat-api/) | 1/3 | 4/0 (4) | absent | absent | 1 | P2.2 | `tests/local_chat_api.rs` `real_answer_only_chat_over_loopback_http`, `real_answer_only_matches_independent_vocabulary` + `scripts/check-qwen36-local-api.sh`. Measured historically: live JSON `Hello`, `finish_reason: length`; no EOS. |
| 39 | [qwen36-local-chat-stream](../../openspec/changes/qwen36-local-chat-stream/) | 1/3 | 3/1 (4) | absent | absent | 1 | P2.2 | `tests/local_chat_api.rs` `real_live_answer_stream_over_loopback_sse`, `real_answer_stream_matches_two_independent_vocabularies` + `scripts/check-qwen36-local-stream.sh`. Measured historically: live SSE `Hello!`, `TokenLimit`, observed TCP reset; no EOS. |
| 40 | [qwen36-packed-text-chat](../../openspec/changes/qwen36-packed-text-chat/) | 2/3 | 5/0 (5) | absent | absent | 1 | P2.1 text-contract | `tests/gguf.rs::real_qwen36_text_chat_matches_packed_jinja` + `scripts/check-qwen36-chat.sh` + `scripts/qwen36-chat-oracle.py`. |
| 41 | [qwen36-standard-sdk-interop](../../openspec/changes/qwen36-standard-sdk-interop/) | 1/2 | 3/1 (4) | absent | absent | 1 | P2.2 | `tests/local_chat_api.rs` `official_python_sdk_reads_real_qwen_json/sse`, `official_anthropic_sdk_counts_and_reads_real_qwen_json/sse` + `scripts/check-qwen36-local-sdks.sh`. |

---

## 2. Requirement crosswalk (71 requirements and 125 scenarios across 42 specs)

Keyed by the **exact requirement heading**. Real ids are cited only where the
source already carries them (`drv-sel-*`, `drv-lane-*`, `nvrtc-sel-*`); the rest
keep their heading as the sole key — no new ids are minted. A named test is a
test that exists at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; where it does not fully cover the requirement, an
explicit **proposed falsification** is given instead of guessing a test name.
"Evidence" states what currently exists, never that it passes.

### 2.1 alternate-driver-support — cuda-driver-selection (6)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| `drv-sel-01` Explicit CUDA request fails closed | `tests/driver.rs::enforce_fails_closed_only_when_an_assertion_was_made`, `tests/cli.rs::cuda_is_explicitly_unavailable_in_cpu_only_build` | inspected (policy tests; no CUDA-failure hardware run) |
| `drv-sel-02` CPU is never substituted for an unavailable CUDA backend | `tests/driver.rs::resolve_from_rejects_a_forced_mismatch`, `tests/cli.rs::cuda_is_explicitly_unavailable_in_cpu_only_build` | inspected |
| `drv-sel-03` Selection is explicit in the build | `tests/cli.rs::cuda_is_explicitly_unavailable_in_cpu_only_build`, `native_text_requires_both_features` | inspected |
| `drv-sel-04` Probe reports only observed runtime facts | `tests/driver.rs` (`detect_uses_only_the_first_banner_line`, `resolve_from_unset_value_is_auto_on_the_real_sources`, `unrecognised_banner_is_unknown_not_guessed`, `detail_strips_control_bytes_not_just_newlines`) | inspected (injected-source and real-source unit cases) |
| `drv-sel-05` Probe failure is distinguishable from parity failure | No dedicated test. Proposed falsification: force a probe error and assert no `CUDA parity PASS` line is emitted. | inspected source ordering (`check_cuda`) — unverified end-to-end |
| `drv-sel-06` Selection performs no host driver mutation | `tests/driver_lane_policy.rs::workflows_and_scripts_never_install_or_load_a_driver` | inspected |

### 2.2 alternate-driver-support — nvdriver-ci-lane (6)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| `drv-lane-01` Lane runs only on a pre-provisioned host | None. Proposed falsification: simulate a driver-mismatched host off-device with fakes and assert the lane refuses before any device work. | blocked (`NOT_RUN`, disposition D-4) |
| `drv-lane-02` The lane never installs or loads a driver | `tests/driver_lane_policy.rs::workflows_and_scripts_never_install_or_load_a_driver`, `the_driver_install_prevention_rule_is_present` | inspected |
| `drv-lane-03` Lane evidence states what executed | None. Proposed falsification: a no-device run must emit the `NOT_RUN`/no-device evidence fields. | blocked (`NOT_RUN`, disposition D-4) |
| `drv-lane-04` Support claims name their tested cell | `tests/driver_lane_policy.rs::top_level_docs_do_not_claim_unverified_driver_support` | inspected (narrow docs check) |
| `drv-lane-05` Lane promotion is a recorded decision | None. Proposed falsification: promotion without a recorded D-5 must fail the gate. | blocked (`NOT_RUN`, disposition D-5) |
| `drv-lane-06` No credentials, keys or firmware in the tree | `tests/driver_lane_policy.rs` rule-presence checks + `PREVENT-DRV-004` scanner | inspected |

### 2.3 Inkling2 packed coda (6 specs, 6 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Interior layer-19 coda residual | `tests/inkling2_coda19.rs::packed_interior_coda_keeps_bank_and_adds_current_in_controlled_and_linked_visits` + `check-inkling2-coda19.sh` | inspected test + oracle |
| Controlled Inkling first coda visit | `tests/inkling2_coda18.rs::actual_coda_entry_commits_only_after_every_stage_on_controlled_predecessors` + `check-inkling2-coda18.sh` | inspected |
| Final global coda visit | `tests/inkling2_coda23.rs::final_global_q8_coda_uses_independent_query_key_value_depth_mixes` + `check-inkling2-coda23.sh` | inspected |
| Atomic controlled coda and head | `tests/inkling2_coda_head_link.rs::six_coda_visits_and_full_head_commit_only_after_success` + `check-inkling2-coda-head.sh` | inspected |
| Checked Q8_0 coda visit | `tests/inkling2_coda20.rs::first_q8_coda_layer_matches_independent_controlled_and_linked_reference` + `check-inkling2-coda20.sh` | inspected |
| Atomic last two sliding coda visits | `tests/inkling2_coda_tail_static.rs::atomically_runs_the_last_two_static_q8_coda_visits` + `check-inkling2-coda-tail-static.sh` | inspected |

### 2.4 Inkling2 first/second core and preludes (8 specs, 10 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| First-pass global core visit with three depth entries | `tests/inkling2_core_global.rs::actual_first_core_global_visit_checks_three_queries_and_rolls_back_twelve_layers` + `check-inkling2-core-global.sh` | inspected |
| Bounded first-pass physical static core segment | `tests/inkling2_core_static.rs::actual_first_core_static_segment_uses_both_depth_queries_and_is_atomic` + `check-inkling2-core-static.sh` | inspected |
| First packed loop visit extends the prelude | `tests/inkling2_first_core.rs::actual_first_core_visit_uses_new_depth_bank_and_rolls_back_all_seven_layers` + `check-inkling2-first-core.sh` | inspected |
| Final global visit of first core pass | `tests/inkling2_final_core_global.rs::actual_final_first_pass_global_visit_checks_four_entry_queries_and_rolls_back_eighteen_layers` + `check-inkling2-final-core-global.sh` | inspected |
| Real layer-zero static sliding attention | `tests/inkling2_swa.rs::actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions` + `check-inkling2-swa.sh` | inspected |
| Failure atomicity | same SWA test (late projection range missing path) | inspected |
| Complete first physical Inkling layer | `tests/inkling2_layer_zero.rs::actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically` + `check-inkling2-layer.sh` | inspected |
| Layer state transaction | same layer-zero test (final convolution failure after expert compute) | inspected |
| Depth mixing across packed static layers | `tests/inkling2_static.rs::actual_inkling2_five_static_layers_match_the_independent_causal_stack` + `check-inkling2-static.sh` | inspected |
| Atomic static prelude step | same static test (late read in last layer) | inspected |

### 2.5 Inkling2 global prelude, packed MoE, repeat-entry, second boundary (4 specs, 5 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Exact packed global attention boundary | `tests/inkling2_prelude.rs::actual_inkling2_complete_prelude_matches_global_dynamic_reference_and_retries` + `check-inkling2-global.sh` | inspected |
| Bounded Inkling GGUF indexing | `tests/inkling2.rs::real_inkling2_descriptors_and_layer_zero_packed_moe_match_oracle`, `nvfp4_descriptors_require_whole_blocks_and_stay_in_the_object` + `check-inkling2-moe.sh` | inspected |
| Checked Inkling routed expert transform | same `tests/inkling2.rs` packed-MoE oracle test | inspected |
| First repeated-layer cross-pass controller operators | `tests/inkling2_repeat_entry.rs::checked_repeat_entry_controllers_use_real_predecessor_banks_and_controlled_mlp_input` + `check-inkling2-repeat-entry.sh` | inspected |
| First core pass second block boundary | `tests/inkling2_second_core_static.rs::actual_second_static_core_checks_new_boundary_bank_and_atomic_rollback` + `check-inkling2-second-core-static.sh` | inspected |

### 2.6 Inkling2 output heads (2 specs, 2 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| All unpadded Inkling output scores | `tests/inkling2_full_output_head.rs::every_actual_unpadded_inkling_cpu_score_matches_controlled_reference` + `check-inkling2-full-output-head.sh` | inspected |
| Isolated Inkling output depth and sampled logits | `tests/inkling2_output_head.rs::actual_inkling_cpu_output_depth_and_sampled_head_with_unpadded_bounds` + `check-inkling2-output-head.sh` | inspected |

### 2.7 Inkling2 raw tokenizer (3)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Exact supported Inkling tokenizer artifact | `tests/inkling2_tokenizer.rs::refuses_unpinned_artifact_before_parsing`, `real_inkling_tokenizer_matches_strata` + `inkling2-tokenizer-oracle.py` | inspected |
| Explicit raw control parsing | `tests/inkling2_tokenizer.rs::real_inkling_tokenizer_matches_strata` + oracle control corpus | inspected (implementation present; task boxes open) |
| Lossless valid token bytes and checked text decode | `tests/inkling2_text_output.rs` decode cases + tokenizer oracle all-ID byte digest | inspected (derived from test names; no single dedicated fn) |

### 2.8 Inkling2 text contract (2 specs, 5 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Named effort and text-history framing | `tests/inkling2_text_chat.rs::actual_text_chat_matches_independent_bytes_and_ids_and_protects_literal_segments` + `inkling2-text-chat-oracle.py` | inspected |
| Named effort and generation boundary | same text-chat test (no-thinking opener, whitespace/empty) | inspected |
| Structural controls stay separate from literal content | same text-chat test (literal structural spelling, private-use marker) | inspected |
| Token-aware text and reasoning | `tests/inkling2_text_output.rs::actual_ids_match_independent_per_token_reasoning_content_and_stops` + `inkling2-text-output-oracle.py` | inspected |
| Stop and failure boundaries | `tests/inkling2_text_output.rs::exact_ids_keep_boundary_safety_invariants_separate_from_parity` | inspected |

### 2.9 nvrtc-generation-selection (4)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| `nvrtc-sel-01` Multi-generation compilation | `src/nvrtc_compat/mod.rs` unit tests `override_stays_first_while_discovered_sort_newest`, `parses_versioned_library_names`; device try-and-accept needs a device. | inspected unit tests; device path unverified (tasks 5/6 open) |
| `nvrtc-sel-02` Explicit override | `src/nvrtc_compat/mod.rs` `override_named_like_a_version_still_sorts_first`, `dedup_collapses_aliased_paths_to_first_spelling` | inspected |
| `nvrtc-sel-03` Observed toolkit | No test asserts the `nvrtc=<major>.<minor>` description string. Proposed falsification: load a module and assert the description names the generation. | unverified (recorded QA string only) |
| `nvrtc-sel-04` Fail closed | `src/nvrtc_compat/mod.rs` `failure_report_names_every_candidate_blocker`, `open_failure_names_the_path_and_stage` | inspected unit tests; end-to-end fail-closed unverified |

### 2.10 Qwen3.6 GGUF foundation (3)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Bounded GGUF index inspection | `tests/gguf.rs::bounded_index_checks_tensor_alignment_extents_and_types` + `check-qwen36-gguf.sh` | inspected |
| Checked common-backend projection | `tests/gguf.rs::row_limits_check_ranges_before_reading_and_reject_nonfinite`, `real_qwen36_all_descriptors_and_quant_rows_match_independent_oracle` | inspected |
| Exact routed and shared FFN behavior | `tests/gguf.rs::real_qwen36_complete_first_block_matches_independent_oracle` (block-0 contains routed+shared FFN) + `qwen36-gguf-oracle.py` | inspected |

### 2.11 Qwen3.6 CPU parity (7 specs, 7 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Stateful Qwen3.6 CPU components | `tests/gguf.rs::real_qwen36_stateful_mixers_match_independent_oracle` + `check-qwen36-operators.sh` | inspected |
| Independently verified packed Qwen3.6 chat feedback | `tests/gguf.rs` `real_chat_feedback_shared_loop`, `real_chat_feedback_context_boundary`, `real_chat_feedback_full_logits` + `check-qwen36-chat-continuation.sh` | inspected |
| Complete recurrent decoder-block behavior | `tests/gguf.rs::real_qwen36_complete_first_block_matches_independent_oracle` + `check-qwen36-block.sh` | inspected |
| Exact first four Qwen3.6 text decoder blocks | `tests/gguf.rs::real_qwen36_four_block_stack_matches_independent_oracle` + `check-qwen36-stack.sh` | inspected |
| Real raw-text Qwen3.6 shared generation | `tests/gguf.rs` `real_qwen36_raw_greedy_uses_shared_loop`, `real_qwen36_raw_greedy_stops_at_context`, `real_qwen36_raw_greedy_rolls_back` + `check-qwen36-greedy.sh` | inspected |
| Verified file-backed CPU base decoder state evolution | `tests/gguf.rs::real_qwen36_full_base_decoder_matches_independent_oracle` + `check-qwen36-base.sh` | inspected |
| Verified real packed head on a raw Qwen3.6 prefix | `tests/gguf.rs::real_qwen36_language_head_matches_independent_vocabulary` + `check-qwen36-head.sh` | inspected |

### 2.12 Qwen3.6 residency (1)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Exact indexed memory categories and bounded file-backed execution | `tests/gguf.rs::real_qwen36_four_block_stack_file_backed_matches_independent_oracle`, `plan-qwen36` index-only + `check-qwen36-stack.sh` | inspected |

### 2.13 Qwen3.6 loopback / text (5 specs, 6 requirements)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Local plain-text Anthropic Messages | `tests/local_chat_api.rs` `anthropic_text_json_and_pure_count_use_the_same_typed_input`, `official_anthropic_sdk_reads_messages_count_and_failures` + `check-qwen36-local-anthropic.sh` | inspected |
| Verified local non-streaming chat | `tests/local_chat_api.rs` `real_answer_only_chat_over_loopback_http`, `real_answer_only_matches_independent_vocabulary` + `check-qwen36-local-api.sh` | measured historically: live loopback JSON `Hello`, `finish_reason: length`; bounded, no EOS |
| Live local SSE text | `tests/local_chat_api.rs` `real_live_answer_stream_over_loopback_sse`, `real_answer_stream_matches_two_independent_vocabularies` + `check-qwen36-local-stream.sh` | measured historically: live SSE `Hello!`, `TokenLimit`, TCP reset; bounded, no EOS |
| Pinned Qwen3.6 plain-text chat requests | `tests/gguf.rs::real_qwen36_text_chat_matches_packed_jinja` + `qwen36-chat-oracle.py` | inspected |
| Shared chat termination | same packed-jinja test (configured terminator wins) | inspected |
| Official SDK interoperability on loopback | `tests/local_chat_api.rs` `official_python_sdk_reads_real_qwen_json/sse`, `official_anthropic_sdk_counts_and_reads_real_qwen_json/sse` + `check-qwen36-local-sdks.sh` | inspected |

### 2.14 session-resident-activations (3)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Validate the complete FP32 pipeline layout | `tests/pipeline.rs::rejects_invalid_layouts_before_any_backend_call` | inspected |
| Keep intermediate CUDA activations in the request workspace | `tests/resident.rs::one_prepared_model_reuses_weights_across_independent_requests`, `prepared_sessions_share_weights_but_not_token_state`; device A/B/A in `check-cuda` | inspected CPU side; device side blocked on hardware |
| Preserve fixture generation and separate hardware evidence | `tests/pipeline.rs::prepared_cpu_logits_match_independent_fixture_reference_for_all_tokens` + `tests/cli.rs`/`tests/runtime.rs`/`tests/sessions.rs` | inspected; hardware cell blocked |

### 2.15 smollm2-cpu (2)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Verified CPU checkpoint | `tests/smollm2.rs::missing_checkpoint_fails_without_generation` + `check-smollm2.sh` | inspected tests; checkpoint absent in the owned store |
| Isolated decode in the shared runtime | `tests/smollm2.rs::true_checkpoint_same_runtime_full_vocab_and_isolation` + `smollm2-oracle.py` | inspected tests; checkpoint absent in the owned store |

### 2.16 strata-parity-baseline (2)

| Exact requirement | Validation | Evidence |
| --- | --- | --- |
| Pinned product comparison | Inventory in `docs/parity/strata-v0.2.38.md` and `docs/parity/upstream-packages-v0.2.38.tsv`. Proposed falsification: a package row with no run evidence must not be reported as parity. | inspected; device/API/perf rows unverified |
| Proof before product parity | Same inventory plus `Runtime::generate_prepared` fixture and SmolLM2 suite. Proposed falsification: a sample checkpoint must never count as a Strata parity cell. | inspected; no live parity proof |

---

## 3. Sprint briefs vs capability index

There are **34 historical sprint briefs across 28 packages**. Exactly one
capability index exists — `openspec/sprints/capabilities/alternate-driver-support.md`
— and it indexes only the active change. The other 27 briefed packages have no
capability index; their briefs are change-local and unindexed.

| Briefed package | Briefs | Capability index? |
| --- | --- | --- |
| alternate-driver-support | 6 | yes (the only one) |
| session-resident-activations | 2 | absent |
| 26 other packages | 1 each | absent |

13 packages have **no brief at all** (`inkling2-first-core-global`,
`first-core-static`, `first-core-visit`, `first-pass-completion`, `first-swa`,
`global-prelude`, `layer-zero`, `packed-moe`, `repeat-entry-controller`,
`second-core-block-boundary`, `static-prelude`, `qwen36-attention-recurrence`,
`nvrtc-generation-selection`). These carry specs and tasks but no sprint route.

Only `alternate-driver-support` also has a `sprint-plan.md` and a traceability
gate; every other package is heading-only. `SPRINTS.md` lists exactly one active
change and explicitly says it is the only routed one.

---

## 4. What carries forward vs what must be re-earned

**Retained (inspected at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`):** source modules under `src/`, the 30+
tests under `tests/`, the `scripts/*-oracle.py` and `*-ranges.tsv` independent
references, the pinned per-layer check scripts, and the `docs/qa/` records. These
are building blocks, not claims.

**Selective revalidation for any 2026 release claim:**

- Re-run the named test and its check script at the new head before any package
  is quoted as working. A green run on `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` is stale by the repo's own rule
  ("run gates at the head you push").
- Re-verify every pinned artifact that is present (GGUF, tokenizer, and the
  SmolLM2 checkpoint if supplied) and its hash at that head; no acquisition or
  download. The oracles are only meaningful against the pinned bytes.
- Treat historical `docs/qa/` notes as **measured historically**, not as current
  pass/fail.

**Reconciled claims (this crosswalk and `gaps.md`):**

- **Parity literal:** `src/main.rs:176` prints the `f32` constants with `Display`,
  so the line is `CUDA parity PASS (atol=0.00001, rtol=0.00001)`; a gate matching
  `atol=1e-5` never matches. The 2026-12-24 Ada QA note records that exact
  decimal. It is historical fixture parity, not a model pass.
- **Live loopback:** the JSON and SSE answers were measured on the real packed
  CPU path, but each is bounded (`Hello`/`Hello!`,
  `finish_reason: length`/`TokenLimit`); neither reaches EOS or proves product
  output.
- **Driver-specific vs stock:** F1–F9 and H1–H6 gate the alternate-driver lane's self-authorized track, which is not P5.1 (the stock P5.1a fixture or the P5.1b calibration); they do not gate stock CPU or the proprietary-CUDA fixture path. H1 is a self-authorized track. Never test negatives on a device: run refusal cases off-device against fakes, never on a device even for a guest.
- **Merge:** 9 paths overlap between the 23-file `c4059b55cb74f056844e89f515a4beab4d4f2f66→1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` set and
  the 135-file `c4059b55cb74f056844e89f515a4beab4d4f2f66→gh/queue-wave2` set; 3 overlaps are CUDA/NVRTC
  (`src/cuda.rs`, `src/main.rs`, `src/nvrtc_compat.rs`) and 6 are stock/gate.
  The wave stays a read-only snapshot; no replay, rebase, cherry-pick or merge
  is proposed. Driver policy wins only on policy overlap if a future authorized
  change is proposed.
- **P6 milestones:** P6.1 is a one-model daily release; P6.2a makes the second
  graph mandatory for any platform claim; P6.2b keeps native, vision,
  speculative, product-surface and multi-device expansions separate. No D-LI
  decision is assumed and a hypothesis is not sign-off.
- **Portfolio facts:** the 38.58 GB Qwen4 base needs no extra trunk, but its
  14.08 GB per-layer token lookup must be placed; the Flash-Next 32.0 / 38.4 GB
  lookup is separate from its routed experts; the DeepSeek 116.84 GB set has
  engram gate/kv but no `engram_embd`, and the 2-of-5 fragment may be an external
  table companion pending a proven manifest, not a base.
- **Decisions:** D-4 and D-5 remain unapproved. A `2027-03-31` expiry or owner
  string in a branch/worktree ledger is a proposal, not host permission. D-7 is
  a gap-inventory choice, not host permission.
- **Qwen3.6:** the prototype 35B pin is historical oracle material, not found as
  an owned asset and not required; the owned Qwen3.6 is a different 27B hybrid.
  Design anchors are the owned sets in [local-models.md](local-models.md); no
  acquisition or download.

**Explicit holds (no new work is claimed here):**

- **Hardware / device:** `drv-lane-01/03/05`, the CUDA-failure paths, the
  session-resident device A/B/A cell, and all Strata device cells stay
  `NOT_RUN`/`blocked`. No new live model run, no CI dispatch, no driver install
  or handoff. LLMs OFF; every run named here is a proposed future experiment.
- **Owner decisions:** D-4 (hardware `NOT_RUN` owner) and D-5 (lane promotion)
  remain open; promotion criteria are not met. D-7 is not host permission.
- **Approvals / watchdog:** this document invents none. The independent-audit
  and watchdog checklist stand as before; a document is not a completion claim.

**No automatic close:** none of the 41 packages is closed by this crosswalk.
Each maps to one target child and a fresh verification; 81 open task boxes stay
open, and checkbox lag (for example `nvrtc-generation-selection` and
`inkling2-raw-tokenizer`, where tests exist but boxes are open) is recorded as a
reconciliation item, not as done work.

**Non-claims:** no requirement is retroactively given an id it did not have; no
test is named that does not exist; no device or release status is upgraded from
a source/test/document inspection alone.
