> Historical only: `2f48f3c70173b3ce40216c83735c348e43f1dfe4` (`openspec/proposals/tree-inventory/test-bindings.md`). Not current evidence, instructions or authorization.

# Test bindings — adopted IDs

**Queue item:** 13 (see `openspec/AUTOMATED-RUN-QUEUE.md`).

Each marker below sits immediately above the named test function. The
binding follows the package's own check script or traceability note; it is
not a name-only match.

**Bound:** 53 unique IDs across 55 test placements. **Unbound:** 2 (`NOT_RUN`).

## Bound

| ID | Test file | Test function | Requirement |
| --- | --- | --- | --- |
| `inkling2-coda-continuation-01` | `tests/inkling2_coda19.rs` | `packed_interior_coda_keeps_bank_and_adds_current_in_controlled_and_linked_visits` | Interior layer-19 coda residual |
| `inkling2-coda-entry-01` | `tests/inkling2_coda18.rs` | `actual_coda_entry_commits_only_after_every_stage_on_controlled_predecessors` | Controlled Inkling first coda visit |
| `inkling2-coda-exit-01` | `tests/inkling2_coda23.rs` | `final_global_q8_coda_uses_independent_query_key_value_depth_mixes` | Final global coda visit |
| `inkling2-coda-head-link-01` | `tests/inkling2_coda_head_link.rs` | `six_coda_visits_and_full_head_commit_only_after_success` | Atomic controlled coda and head |
| `inkling2-coda-q8-01` | `tests/inkling2_coda20.rs` | `first_q8_coda_layer_matches_independent_controlled_and_linked_reference` | Checked Q8_0 coda visit |
| `inkling2-coda-tail-static-01` | `tests/inkling2_coda_tail_static.rs` | `atomically_runs_the_last_two_static_q8_coda_visits` | Atomic last two sliding coda visits |
| `inkling2-first-core-global-01` | `tests/inkling2_core_global.rs` | `actual_first_core_global_visit_checks_three_queries_and_rolls_back_twelve_layers` | First-pass global core visit with three depth entries |
| `inkling2-first-core-static-01` | `tests/inkling2_core_static.rs` | `actual_first_core_static_segment_uses_both_depth_queries_and_is_atomic` | Bounded first-pass physical static core segment |
| `inkling2-first-core-visit-01` | `tests/inkling2_first_core.rs` | `actual_first_core_visit_uses_new_depth_bank_and_rolls_back_all_seven_layers` | First packed loop visit extends the prelude |
| `inkling2-first-pass-completion-01` | `tests/inkling2_final_core_global.rs` | `actual_final_first_pass_global_visit_checks_four_entry_queries_and_rolls_back_eighteen_layers` | Final global visit of first core pass |
| `inkling2-first-swa-01` | `tests/inkling2_swa.rs` | `actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions` | Real layer-zero static sliding attention |
| `inkling2-first-swa-02` | `tests/inkling2_swa.rs` | `actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions` | Failure atomicity |
| `inkling2-full-output-head-01` | `tests/inkling2_full_output_head.rs` | `every_actual_unpadded_inkling_cpu_score_matches_controlled_reference` | All unpadded Inkling output scores |
| `inkling2-global-prelude-01` | `tests/inkling2_prelude.rs` | `actual_inkling2_complete_prelude_matches_global_dynamic_reference_and_retries` | Exact packed global attention boundary |
| `inkling2-layer-zero-01` | `tests/inkling2_layer_zero.rs` | `actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically` | Complete first physical Inkling layer |
| `inkling2-layer-zero-02` | `tests/inkling2_layer_zero.rs` | `actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically` | Layer state transaction |
| `inkling2-packed-moe-01` | `tests/inkling2.rs` | `real_inkling2_descriptors_and_layer_zero_packed_moe_match_oracle` | Bounded Inkling GGUF indexing |
| `inkling2-packed-moe-02` | `tests/inkling2.rs` | `real_inkling2_descriptors_and_layer_zero_packed_moe_match_oracle` | Checked Inkling routed expert transform |
| `inkling2-raw-tokenizer-01` | `tests/inkling2_tokenizer.rs` | `refuses_unpinned_artifact_before_parsing` | Exact supported Inkling tokenizer artifact |
| `inkling2-raw-tokenizer-01` | `tests/inkling2_tokenizer.rs` | `real_inkling_tokenizer_matches_strata` | Exact supported Inkling tokenizer artifact |
| `inkling2-raw-tokenizer-02` | `tests/inkling2_tokenizer.rs` | `real_inkling_tokenizer_matches_strata` | Explicit raw control parsing |
| `inkling2-raw-tokenizer-03` | `tests/inkling2_tokenizer.rs` | `real_inkling_tokenizer_matches_strata` | Lossless valid token bytes and checked text decode |
| `inkling2-repeat-entry-controller-01` | `tests/inkling2_repeat_entry.rs` | `checked_repeat_entry_controllers_use_real_predecessor_banks_and_controlled_mlp_input` | First repeated-layer cross-pass controller operators |
| `inkling2-sampled-output-head-01` | `tests/inkling2_output_head.rs` | `actual_inkling_cpu_output_depth_and_sampled_head_with_unpadded_bounds` | Isolated Inkling output depth and sampled logits |
| `inkling2-second-core-block-boundary-01` | `tests/inkling2_second_core_static.rs` | `actual_second_static_core_checks_new_boundary_bank_and_atomic_rollback` | First core pass second block boundary |
| `inkling2-static-prelude-01` | `tests/inkling2_static.rs` | `actual_inkling2_five_static_layers_match_the_independent_causal_stack` | Depth mixing across packed static layers |
| `inkling2-static-prelude-02` | `tests/inkling2_static.rs` | `actual_inkling2_five_static_layers_match_the_independent_causal_stack` | Atomic static prelude step |
| `inkling2-text-chat-prompt-01` | `tests/inkling2_text_chat.rs` | `actual_text_chat_matches_independent_bytes_and_ids_and_protects_literal_segments` | Named effort and text-history framing |
| `inkling2-text-chat-prompt-02` | `tests/inkling2_text_chat.rs` | `actual_text_chat_matches_independent_bytes_and_ids_and_protects_literal_segments` | Named effort and generation boundary |
| `inkling2-text-chat-prompt-03` | `tests/inkling2_text_chat.rs` | `actual_text_chat_matches_independent_bytes_and_ids_and_protects_literal_segments` | Structural controls stay separate from literal content |
| `inkling2-text-output-dialect-01` | `tests/inkling2_text_output.rs` | `actual_ids_match_independent_per_token_reasoning_content_and_stops` | Token-aware text and reasoning |
| `inkling2-text-output-dialect-02` | `tests/inkling2_text_output.rs` | `exact_ids_keep_boundary_safety_invariants_separate_from_parity` | Stop and failure boundaries |
| `qwen36-gguf-foundation-01` | `tests/gguf.rs` | `bounded_index_checks_tensor_alignment_extents_and_types` | Bounded GGUF index inspection |
| `qwen36-gguf-foundation-02` | `tests/gguf.rs` | `real_qwen36_all_descriptors_and_quant_rows_match_independent_oracle` | Checked common-backend projection |
| `qwen36-gguf-foundation-03` | `tests/gguf.rs` | `real_qwen36_stateful_mixers_match_independent_oracle` | Exact routed and shared FFN behavior |
| `qwen36-attention-recurrence-01` | `tests/gguf.rs` | `real_qwen36_stateful_mixers_match_independent_oracle` | Stateful Qwen3.6 CPU components |
| `qwen36-decoder-block-01` | `tests/gguf.rs` | `real_qwen36_complete_first_block_matches_independent_oracle` | Complete recurrent decoder-block behavior |
| `qwen36-four-block-stack-01` | `tests/gguf.rs` | `real_qwen36_four_block_stack_matches_independent_oracle` | Exact first four Qwen3.6 text decoder blocks |
| `qwen36-file-backed-01` | `tests/gguf.rs` | `real_qwen36_four_block_stack_file_backed_matches_independent_oracle` | Exact indexed memory categories and bounded file-backed execution |
| `qwen36-streamed-base-01` | `tests/gguf.rs` | `real_qwen36_full_base_decoder_matches_independent_oracle` | Verified file-backed CPU base decoder state evolution |
| `qwen36-vocabulary-head-01` | `tests/gguf.rs` | `real_qwen36_language_head_matches_independent_vocabulary` | Verified real packed head on a raw Qwen3.6 prefix |
| `qwen36-packed-text-chat-01` | `tests/gguf.rs` | `real_qwen36_text_chat_matches_packed_jinja` | Pinned Qwen3.6 plain-text chat requests |
| `qwen36-packed-text-chat-02` | `tests/gguf.rs` | `real_answer_only_chat_over_loopback_http` | Shared chat termination |
| `qwen36-greedy-generation-01` | `tests/gguf.rs` | `real_qwen36_raw_greedy_uses_shared_loop` | Real raw-text Qwen3.6 shared generation |
| `qwen36-chat-continuation-01` | `tests/gguf.rs` | `real_chat_feedback_shared_loop` | Independently verified packed Qwen3.6 chat feedback |
| `qwen36-local-chat-api-01` | `tests/local_chat_api.rs` | `loopback_chat_has_structured_stops_usage_and_errors` | Verified local non-streaming chat |
| `qwen36-local-chat-stream-01` | `tests/local_chat_api.rs` | `text_frames_arrive_live_and_finish_with_exact_usage` | Live local SSE text |
| `qwen36-anthropic-local-messages-01` | `tests/local_chat_api.rs` | `anthropic_text_json_and_pure_count_use_the_same_typed_input` | Local plain-text Anthropic Messages |
| `qwen36-standard-sdk-interop-01` | `tests/local_chat_api.rs` | `official_sdks_read_the_suite_and_raise_on_failures` | Official SDK interoperability on loopback |
| `session-resident-activations-01` | `tests/pipeline.rs` | `rejects_invalid_layouts_before_any_backend_call` | Validate the complete FP32 pipeline layout |
| `session-resident-activations-02` | `tests/resident.rs` | `one_prepared_model_reuses_weights_across_independent_requests` | Keep intermediate CUDA activations in the request workspace |
| `session-resident-activations-03` | `tests/cli.rs` | `cpu_cli_runs_all_models` | Preserve fixture generation and separate hardware evidence |
| `smollm2-cpu-01` | `tests/smollm2.rs` | `missing_checkpoint_fails_without_generation` | Verified CPU checkpoint |
| `smollm2-cpu-01` | `tests/smollm2.rs` | `true_checkpoint_same_runtime_full_vocab_and_isolation` | Verified CPU checkpoint |
| `smollm2-cpu-02` | `tests/smollm2.rs` | `true_checkpoint_same_runtime_full_vocab_and_isolation` | Isolated decode in the shared runtime |

## Unbound

| ID | Reason |
| --- | --- |
| `strata-parity-baseline-01` | Parity ledger/record requirement; no executable test in this branch. |
| `strata-parity-baseline-02` | Parity ledger/record requirement; no executable test in this branch. |

## What this proves

- The marker covers the named test file; the function is the evidence the
  package's own check script runs (or the traceability note names).

## What this does not prove

- A marker is a binding, not a hardware run or a model-level claim.
- The two unbound parity requirements remain uncovered and `NOT_RUN`.
