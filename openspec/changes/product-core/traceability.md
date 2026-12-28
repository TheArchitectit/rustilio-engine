# Traceability — product-core (P1)

**State:** P1.1 (SL-0005) is implemented and exercised by tests at the landed
head recorded in the slice ledger; independent audit is pending. P1.2 remains a
planned contract with no implementation. A green fixture is not a model run, a
fit claim, a usable-context claim or a quality result; no owned weight body was
read by this slice's fixtures.

| Requirement (exact) | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Checked ingest and stable artifact identity | [P1.1a](sprints/01-artifact-lifecycle.md#p11a--checked-ingest-and-identity) | 1.1a.1–1.1a.3 | `src/artifact/mod.rs` (`FileIdentity`, `HeldArtifact`, `ArtifactStore::record_identity`, `label_artifact`); `tests/artifact_lifecycle.rs`: `hardlink_aliases_share_one_identity_and_one_digest`, `same_size_same_time_different_inode_is_rejected`, `candidate_labelling_reads_only_the_header_prefix`, `a_complete_set_records_whole_file_evidence_only_when_every_shard_is_digested`, `a_missing_shard_cannot_be_digested_as_a_complete_candidate`; `evidence/p11/00-summary.md` | synthetically generated fixtures only; no owned artifact body was read; whole-file digest is implemented but no owned whole-file digest was re-measured in this slice |
| Shard joins and tensor-level type truth | [P1.1a](sprints/01-artifact-lifecycle.md#p11a--checked-ingest-and-identity) / [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1a.2, 1.1b.1 | `src/artifact/mod.rs` (`ShardSet::join`, `check_bindings`, `check_labels`, `CandidateLabel`); `src/artifact/gguf.rs` (per-tensor dtype/shape/offset/span); `tests/artifact_lifecycle.rs`: `shard_join_accepts_a_complete_declared_set`, `shard_join_reports_missing_duplicate_and_out_of_range_indices`, `shard_join_rejects_duplicate_and_conflicting_tensor_tables`, `tensor_types_come_from_each_table_entry_not_the_file_label`, `a_label_no_tensor_matches_is_reported_as_misleading`, `contradictory_binding_declarations_are_rejected_with_both_facts`, `an_unsupported_tensor_type_is_a_typed_failure` | label heuristics are advisory token matching; no owned shard set was joined; no real mixed-type pack was read |
| Absent component tables are declared dependencies, not inferred omissions | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.4 | `src/artifact/mod.rs` (`ComponentTable`, `check_artifact`, `bind_companion`, `ArtifactStore::observe`, `retain_companion`); `tests/artifact_lifecycle.rs`: `an_absent_required_component_records_dependency_unknown_and_fails_closed`, `the_unproven_companion_set_is_not_a_base_and_is_never_scrap`, `a_required_companion_with_no_manifest_fails_before_staging` | component presence is declared by manifest prefix; the real DeepSeek `engram_*` naming and shard index were not read; no real companion was bound; pairing stays unproven |
| One adapter contract and transactional load | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.2, 1.1b.3 | `src/artifact/gguf.rs` and `src/artifact/native.rs` (one container-neutral `ArtifactView`); `tests/artifact_lifecycle.rs`: `gguf_and_native_adapters_produce_the_same_checked_view`, `a_staging_failure_drops_every_staged_buffer_and_leaves_no_artifact`, `a_failure_after_staging_leaves_nothing_registered`, `an_over_budget_load_is_refused_before_any_staging`; `tests/artifact_strata_adapter.rs`: `the_native_index_maps_to_the_same_view_schema`; `evidence/p11/01-gates.txt` | native parity uses a synthetic native directory and a synthetic STRATA vision pack, not an owned pack; rollback cost is unmeasured; the byte budget is a declared ceiling, not the P3.2a admission contract |
| Immutable prepared graph and request-owned state | [P1.2a](sprints/02-graph-state.md#p12a--immutable-model-state-and-operator-matching) | 1.2a.1 | none yet — proposed | no prepared graph exists; the P1.1 `PreparedArtifact` is a checked view plus staged bytes, not a graph |
| Explicit operator capability matching | [P1.2a](sprints/02-graph-state.md#p12a--immutable-model-state-and-operator-matching) | 1.2a.2, 1.2a.3 | none yet — proposed | operator set and the P3.2a resource contract are not consumed here |
| Independent CPU oracle over two owned graphs | [P1.2b](sprints/02-graph-state.md#p12b--independent-oracle-and-two-graphs) | 1.2b.1–1.2b.3 | none yet — proposed | oracle and both graphs remain unimplemented and separately authorized |

## Scenario coverage for P1.1

- `Checked ingest and stable artifact identity`: hardlink alias and one-inode
  identity (`hardlink_aliases_share_one_identity_and_one_digest`); inode swap
  with equal size and mtime (`same_size_same_time_different_inode_is_rejected`);
  missing shard and partial-set labels (`shard_join_reports_missing_duplicate_and_out_of_range_indices`,
  `a_missing_shard_cannot_be_digested_as_a_complete_candidate`); duplicate and
  conflicting shards (`shard_join_rejects_duplicate_and_conflicting_tensor_tables`);
  sparse evidence without a body read (`candidate_labelling_reads_only_the_header_prefix`).
- `Shard joins and tensor-level type truth`: mixed-type shard set classified
  per table entry (`tensor_types_come_from_each_table_entry_not_the_file_label`);
  misleading label reported while the table wins
  (`a_label_no_tensor_matches_is_reported_as_misleading`); binding
  contradiction carries the tensor name and both facts
  (`contradictory_binding_declarations_are_rejected_with_both_facts`).
- `One adapter contract and transactional load`: GGUF and native produce the
  same tensor, metadata and sidecar view
  (`gguf_and_native_adapters_produce_the_same_checked_view`,
  `the_native_index_maps_to_the_same_view_schema`); failure during staging and
  after staging leaves nothing published
  (`a_staging_failure_drops_every_staged_buffer_and_leaves_no_artifact`,
  `a_failure_after_staging_leaves_nothing_registered`).
- `Absent component tables are declared dependencies`: absent required
  component records dependency-unknown and fails closed
  (`an_absent_required_component_records_dependency_unknown_and_fails_closed`);
  the 2-of-5 set is not a base, is retained, and binds only by a proving
  manifest (`the_unproven_companion_set_is_not_a_base_and_is_never_scrap`);
  missing/unproven companion fails before staging
  (`a_required_companion_with_no_manifest_fails_before_staging`).

## Gaps carried forward

- Whole-file identity, usable context and quality remain unproven for every
  owned candidate. The implementation can stream and record a whole-file
  digest, but P1.1's fixtures are synthetic and no owned body was re-digested;
  the portfolio manifest's measured rows remain the only owned digest record.
- The M-13 record in `../product-evidence/portfolio-manifest.md` is unchanged:
  `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`
  (whole-file, measured 2026-12-27). This slice neither fetched nor re-read it.
- The GGUF adapter is a bounded directory parser inside `src/artifact/gguf.rs`;
  the candle-backed `src/gguf.rs` index still exists for the existing readers.
  Two parsers can drift, and reconciling them is follow-up work, not a result.
- The native adapter's real-container bridge (`NativeDirectory::from_strata`) is
  exercised against a synthetic STRATA vision pack, never an owned pack
  (M-07/M-08 were not read).
- Component presence is a manifest-declared tensor-name prefix. The real
  DeepSeek 3-shard set's `engram_*` names and the 2-of-5 set's member file were
  not read; requirement, pairing and index remain unproven and are not inferred.
- The load budget is a declared max staged-byte ceiling. The full P3.2a
  resource contract, admission and allocation refusal belong to P1.2a.
- P1.2 requires the P3.2a resource contract; without it, admission is a shape
  check, not a budget.
- No device, driver, tiering or performance work is in P1; those remain P4/P5
  and separately gated.
