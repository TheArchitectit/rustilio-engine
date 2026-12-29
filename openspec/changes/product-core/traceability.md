# Traceability — product-core (P1)

**State:** P1.1 (SL-0005) is implemented and exercised by tests. The independent
audit recorded PASS WITH FINDINGS at commit `3cf8a09` in
`docs/review-2026/audit/p11-2026-12-28.md`; the five MED findings are fixed in
the follow-up commit recorded by the slice ledger and the re-audit is pending.
P1.2a is implemented and exercised by tests; its record, including the head
each result was measured at and the gates that do not pass, is
`evidence/p12/00-summary.md`. The independent reviews of P1.2a are recorded in
`reviews/p12a-graph-state.md`; P1.2a is accepted on the claim ledger, and its
post-commit audit recorded PASS WITH FINDINGS at the `v0.1.0-alpha.38` tag in
`docs/review-2026/audit/p12a-2026-12-28.md`. P1.2b implements the oracle and the family seam; the comparison of the runtime against the oracle was run and fails at all 36 compared positions, so product-core-08 stays open on the measured failure, not on absence of code. A green fixture is not a
model run, a fit claim, a usable-context claim or a quality result; no owned
weight body was read by either slice's fixtures.

| Requirement (exact) | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Checked ingest and stable artifact identity | [P1.1a](sprints/01-artifact-lifecycle.md#p11a--checked-ingest-and-identity) | 1.1a.1–1.1a.3 | `src/artifact/mod.rs` (`FileIdentity`, `require_digest`, `HeldArtifact`, `measure_whole_file`, `ArtifactStore::record_identity`, `observe`, `observe_set`); `tests/artifact_lifecycle.rs`: `hardlink_aliases_share_one_identity_and_one_digest`, `same_size_same_time_different_inode_is_rejected`, `candidate_labelling_reads_a_bounded_prefix_without_a_digest`, `a_complete_set_records_whole_file_evidence_only_when_every_shard_is_digested`, `a_missing_shard_cannot_be_digested_as_a_complete_candidate`, `candidate_records_carry_their_identity_tuple`, `verify_same_rejects_differing_measured_digests`, `an_expected_digest_*`, `a_matching_expected_digest_is_accepted_and_published`, `measure_whole_file_refuses_a_descriptor_that_changed_before_the_stream`; unit `artifact::tests::measure_whole_file_verifies_the_descriptor_after_the_stream`; `evidence/p11/00-summary.md` | synthetically generated fixtures only; no owned artifact body was read; whole-file digest is implemented and expected-digest admission is enforced, but no owned whole-file digest was re-measured in this slice |
| Shard joins and tensor-level type truth | [P1.1a](sprints/01-artifact-lifecycle.md#p11a--checked-ingest-and-identity) / [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1a.2, 1.1b.1 | `src/artifact/mod.rs` (`ShardSet::join`, `ArtifactStore::load_shards`, `check_bindings`, `check_labels`, `CandidateLabel`); `src/artifact/gguf.rs` (per-tensor dtype/shape/offset/span); `tests/artifact_lifecycle.rs`: `shard_join_accepts_a_complete_declared_set`, `shard_join_reports_missing_duplicate_and_out_of_range_indices`, `shard_join_rejects_duplicate_and_conflicting_tensor_tables`, `a_shard_set_is_admitted_as_one_artifact_from_its_own_files`, `a_shard_set_with_an_absent_component_fails_closed_with_its_identities`, `tensor_types_come_from_each_table_entry_not_the_file_label`, `a_label_no_tensor_matches_is_reported_as_misleading`, `contradictory_binding_declarations_are_rejected_with_both_facts`, `an_unsupported_tensor_type_is_a_typed_failure` | label heuristics are advisory token matching; no owned shard set was joined; no real mixed-type pack was read. **F9 gap:** the sprint's "maps each tensor to a declared operator type" / requirement 03's "accepted only if a declared operator supports that dtype" is not implemented in P1.1; the checked view maps each tensor to `DType` only, and operator capability matching is the P1.2a requirement `Explicit operator capability matching` (task 1.2a.2). The requirement-03 row here claims dtype/shape truth, not operator acceptance. |
| Absent component tables are declared dependencies, not inferred omissions | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.4 | `src/artifact/mod.rs` (`ComponentDecl::with_expected_parts`, `ComponentTable`, `check_artifact`, `bind_companion_parts`, `ArtifactStore::observe`, `observe_set`, `retain_companion`, `load` with companions); `tests/artifact_lifecycle.rs`: `an_absent_required_component_records_dependency_unknown_and_fails_closed`, `the_unproven_companion_set_is_not_a_base_and_is_never_scrap`, `a_required_companion_with_no_manifest_fails_before_staging`, `a_proven_multi_part_companion_is_admitted_as_one_identity`, `a_companion_with_the_wrong_expected_index_is_refused` | component presence is declared by manifest prefix; the real DeepSeek `engram_*` naming and shard index were not read; no real companion was bound; pairing stays unproven. The 2-of-5 shape is exercised synthetically with two parts (indices 1 and 14) and base-declared `expected_parts`. |
| One adapter contract and transactional load | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.1–1.1b.3 | `src/artifact/gguf.rs` and `src/artifact/native.rs` (one container-neutral `ArtifactView`; `PreparedArtifact` parts keep each file's own frame); `tests/artifact_lifecycle.rs`: `gguf_and_native_adapters_produce_the_same_checked_view`, `a_staging_failure_drops_every_staged_buffer_and_leaves_no_artifact`, `a_failure_after_staging_leaves_nothing_registered`, `a_late_identity_bookkeeping_failure_does_not_publish`, `an_over_budget_load_is_refused_before_any_staging`, `an_expected_digest_mismatch_is_rejected_before_publish`; `tests/artifact_strata_adapter.rs`: `the_native_index_maps_to_the_same_view_schema`; `evidence/p11/01-gates.txt` | native parity uses a synthetic native directory and a synthetic STRATA vision pack, not an owned pack; rollback cost is unmeasured; the byte budget is a declared ceiling, not the P3.2a admission contract. **F8 gap:** `NativeAdapter` consumes a caller-supplied `NativeDirectory`; it bounds and re-checks the declarations but does not re-derive them from the held bytes. STRATA must come through `from_strata` (real index with its own section digests); a bare native file relies on the caller's parser. |
| Immutable prepared graph and request-owned state | [P1.2a](sprints/02-graph-state.md#p12a--immutable-model-state-and-operator-matching) | 1.2a.1 | `src/graph_state/graph.rs` (`PreparedGraph`, `StatePlan`); `src/graph_state/session.rs` (`Session`, `RequestState`); `tests/graph_state.rs`: `two_interleaved_sessions_keep_their_own_outputs`, `an_errored_session_is_unusable_and_perturbs_nothing`, `a_request_beyond_the_admitted_state_is_refused_before_execution` | the graph is the toy bigram projection, not the owned Phase 1 artifact; test results are recorded in `evidence/p12/00-summary.md` |
| Explicit operator capability matching | [P1.2a](sprints/02-graph-state.md#p12a--immutable-model-state-and-operator-matching) | 1.2a.2, 1.2a.3 | `src/graph_state/capability.rs` (`OperatorCapability`, `TensorRequirement`, `match_tensor`, `MatchError`); `src/graph_state/dispatch.rs`; `src/graph_state/admission.rs` (`Demand`, `Budget`, `close`); `tests/graph_state.rs`: `each_tensor_dispatches_only_to_an_operator_covering_its_dtype`, `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact`, `a_tensor_with_no_operator_for_the_backend_is_refused`, `a_backend_of_another_kind_than_the_plan_is_refused`, `a_tensor_outside_every_operator_shape_is_refused`, `an_operator_bound_to_a_kernel_for_another_dtype_covers_nothing`, `an_over_budget_load_is_refused_before_reading_any_tensor_byte`, `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte`, `an_unknown_term_is_refused_even_when_the_load_is_also_over_budget`, `a_plan_that_leaves_a_model_term_undeclared_is_refused`, `a_demand_equal_to_the_budget_is_accepted_and_one_byte_more_is_refused`, `generation_stops_once_the_last_token_is_known`, `a_token_with_no_column_in_the_primary_tensor_is_refused`, `a_session_buffer_past_an_admitted_term_is_refused`; `evidence/p12/00-summary.md` | this row owns the F9 gap above; no existing Q6_K decoder cross-checks the quantized fixture; test results are recorded in `evidence/p12/00-summary.md` |
| Independent CPU oracle over the owned graph | [P1.2b](sprints/02-graph-state.md#p12b--independent-oracle-then-cumulative-model-support) | 1.2b.1–1.2b.3 | none yet — proposed | the oracle and the Phase 1 graph are implemented; the runtime-against-oracle comparison fails at all 36 compared positions, so product-core-08 stays open on the measured failure, not on absence of code; later models are a queue |

## Scenario coverage for P1.1

- `Checked ingest and stable artifact identity`: hardlink alias and one-inode
  identity (`hardlink_aliases_share_one_identity_and_one_digest`); inode swap
  with equal size and mtime (`same_size_same_time_different_inode_is_rejected`);
  expected-digest admission including unmeasured and mismatch refusal
  (`an_expected_digest_*`, `a_matching_expected_digest_is_accepted_and_published`,
  `verify_same_rejects_differing_measured_digests`); candidate identity records
  (`candidate_records_carry_their_identity_tuple`); missing shard and
  partial-set labels (`shard_join_reports_missing_duplicate_and_out_of_range_indices`,
  `a_missing_shard_cannot_be_digested_as_a_complete_candidate`); duplicate and
  conflicting shards (`shard_join_rejects_duplicate_and_conflicting_tensor_tables`);
  bounded-prefix evidence without a digest
  (`candidate_labelling_reads_a_bounded_prefix_without_a_digest`).
- `Shard joins and tensor-level type truth`: every typed join failure
  (`shard_join_*`); a real three-file shard set admitted as one artifact
  (`a_shard_set_is_admitted_as_one_artifact_from_its_own_files`); a shard set
  labelled with component declarations and refused when a component is absent
  (`a_shard_set_with_an_absent_component_fails_closed_with_its_identities`);
  mixed-type shard set classified per table entry
  (`tensor_types_come_from_each_table_entry_not_the_file_label`); misleading
  label reported while the table wins
  (`a_label_no_tensor_matches_is_reported_as_misleading`); binding contradiction
  carries the tensor name and both facts
  (`contradictory_binding_declarations_are_rejected_with_both_facts`).
- `One adapter contract and transactional load`: GGUF and native produce the
  same tensor, metadata and sidecar view
  (`gguf_and_native_adapters_produce_the_same_checked_view`,
  `the_native_index_maps_to_the_same_view_schema`); failure during staging,
  after staging and at the final identity bookkeeping leaves nothing published
  (`a_staging_failure_drops_every_staged_buffer_and_leaves_no_artifact`,
  `a_failure_after_staging_leaves_nothing_registered`,
  `a_late_identity_bookkeeping_failure_does_not_publish`); whole-file measure
  verifies the held descriptor before and after the stream
  (`measure_whole_file_refuses_a_descriptor_that_changed_before_the_stream`,
  unit `measure_whole_file_verifies_the_descriptor_after_the_stream`).
- `Absent component tables are declared dependencies`: absent required
  component records dependency-unknown and fails closed
  (`an_absent_required_component_records_dependency_unknown_and_fails_closed`);
  the unproven set is not a base, is retained, and binds only by a proving
  manifest (`the_unproven_companion_set_is_not_a_base_and_is_never_scrap`);
  a multi-part manifest binds each part in its own frame and is admitted as one
  identity (`a_proven_multi_part_companion_is_admitted_as_one_identity`);
  wrong expected part and missing/unproven companion fail closed
  (`a_companion_with_the_wrong_expected_index_is_refused`,
  `a_required_companion_with_no_manifest_fails_before_staging`).

## Gaps carried forward

- Whole-file identity, usable context and quality remain unproven for every
  owned candidate. The implementation can stream and record a whole-file
  digest and enforces an expected digest at admission, but P1.1's fixtures are
  synthetic and no owned body was re-digested; the portfolio manifest's measured
  rows remain the only owned digest record.
- The M-13 record in `../product-evidence/portfolio-manifest.md` is unchanged:
  `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`
  (whole-file, measured 2026-12-27). This slice neither fetched nor re-read it.
- The GGUF adapter is a bounded prefix parser inside `src/artifact/gguf.rs`;
  the candle-backed `src/gguf.rs` index still exists for the existing readers.
  Two parsers can drift, and reconciling them is follow-up work, not a result.
  The prefix may include the first body bytes when the header is smaller than
  the window; no body is decoded, hashed or interpreted and the evidence stays
  `SparseHeader` (audit F6 wording fix).
- The native adapter's real-container bridge (`NativeDirectory::from_strata`) is
  exercised against a synthetic STRATA vision pack, never an owned pack
  (M-07/M-08 were not read). A bare native file trusts a caller-parsed
  directory; the trust boundary is documented in `src/artifact/native.rs`
  (audit F8).
- Component presence is a manifest-declared tensor-name prefix. The real
  DeepSeek 3-shard set's `engram_*` names and the 2-of-5 set's member file were
  not read; requirement, pairing and index remain unproven and are not
  inferred. The multi-part path and base-declared `expected_parts` are exercised
  synthetically only.
- The load budget is a declared max staged-byte ceiling. The full P3.2a
  resource contract, admission and allocation refusal belong to P1.2a.
- **F9 gap (named):** operator-capability acceptance for each tensor is the
  `Explicit operator capability matching` requirement (P1.2a, task 1.2a.2), not
  P1.1. P1.1 records dtype/shape/offset/span truth; it does not assert that a
  declared operator supports a dtype.
- P1.2 requires the P3.2a resource contract; without it, admission is a shape
  check, not a budget.
- No device, driver, tiering or performance work is in P1; those remain P4/P5
  and separately gated.
