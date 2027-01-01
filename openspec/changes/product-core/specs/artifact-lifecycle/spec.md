## ADDED Requirements

### Requirement: Checked ingest and stable artifact identity
<!-- id: product-core-02 -->

Before an artifact is admitted, the engine SHALL validate its manifest, tensor table, shard coverage and byte ranges, and SHALL bind it to `(dev, ino, len, mtime, ctime, whole-file SHA-256, header-coverage state)`; every later read SHALL use the descriptor verified at ingest, and a path reopen resolving to another inode SHALL be rejected even when size and timestamps match.

#### Scenario: Complete artifact with hardlink aliases
- **WHEN** a complete owned GGUF and its hardlink aliases are ingested
- **THEN** they resolve to one inode and one identity, and one whole-file SHA-256 is recorded for that inode

#### Scenario: Inode swap or incomplete coverage
- **WHEN** a reopen resolves to a different inode, a shard is missing, or coverage is partial
- **THEN** ingest fails closed, no artifact is registered, and a partial set is never reported as a complete base

#### Scenario: Duplicate or conflicting shards
- **WHEN** two offered shards declare the same index, an index outside the declared count, or the same tensor name with a different dtype, shape, offset or span
- **THEN** the join fails with the shard indexes and both facts, and no tensor from that set is admitted

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-02 | RECORD | `src/artifact/mod.rs`, `src/artifact/gguf.rs`, `openspec/changes/product-core/design.md` | `tests/artifact_lifecycle.rs` `hardlink_aliases_share_one_identity_and_one_digest`, `same_size_same_time_different_inode_is_rejected`, `a_missing_shard_cannot_be_digested_as_a_complete_candidate`, `identity_checks_refuse_a_directory`, `the_identity_tuple_is_stable_across_a_plain_reopen`, `verify_same_rejects_differing_measured_digests` and `a_matching_expected_digest_is_accepted_and_published` |

### Requirement: Shard joins and tensor-level type truth
<!-- id: product-core-03 -->

For a sharded or mixed-type artifact the engine SHALL join shards by declared index and SHALL check every tensor's dtype, shape, offset and span against the tensor table; filename and `general.file_type` SHALL be advisory. The engine SHALL report discrepancies without reinterpreting bytes or silently changing precision. Contradictions between the checked tensor directory and a required per-tensor manifest or shard declaration SHALL reject the artifact.

#### Scenario: Mixed-type shard set
- **WHEN** a multi-shard pack declares one file type but its tensor table contains several dtypes
- **THEN** each tensor is classified from its own table entry and accepted only if a declared operator supports that dtype

#### Scenario: Binding declarations disagree
- **WHEN** a tensor's dtype or shape contradicts the required per-tensor manifest or another shard
- **THEN** the join fails with the tensor name and both facts, and no tensor from that artifact executes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-03 | RECORD | `src/artifact/gguf.rs`, `src/artifact/native.rs`, `openspec/changes/product-core/design.md` | `tests/artifact_lifecycle.rs` `shard_join_accepts_a_complete_declared_set`, `shard_join_reports_missing_duplicate_and_out_of_range_indices`, `shard_join_rejects_duplicate_and_conflicting_tensor_tables`, `tensor_types_come_from_each_table_entry_not_the_file_label`, `a_label_no_tensor_matches_is_reported_as_misleading`, `an_unsupported_tensor_type_is_a_typed_failure` and `gguf_and_native_adapters_produce_the_same_checked_view` |

### Requirement: One adapter contract and transactional load
<!-- id: product-core-04 -->

GGUF and native adapters SHALL produce the same checked artifact view for the runtime, SHALL keep container parsing and family layout inside the adapter, and SHALL publish a prepared model only after identity, shards, tensors and the resource budget pass; any failure SHALL drop staged state so that a retry starts from no registered artifact and no reusable partial buffers.

#### Scenario: Same model through both containers
- **WHEN** an owned model family is inspected through its GGUF and native forms
- **THEN** both adapters expose the same tensor, metadata and sidecar fields, with container differences confined to the adapter

#### Scenario: Failure mid-load
- **WHEN** a check fails after some staging has occurred
- **THEN** the transaction rolls back, no artifact is executable, and the failure names the stage and the offending fact

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-04 | RECORD | `src/artifact/mod.rs`, `src/artifact/gguf.rs`, `src/artifact/native.rs`, `openspec/changes/product-core/design.md` | `tests/artifact_lifecycle.rs` `a_staging_failure_drops_every_staged_buffer_and_leaves_no_artifact`, `a_failure_after_staging_leaves_nothing_registered`, `an_over_budget_load_is_refused_before_any_staging`, `a_late_identity_bookkeeping_failure_does_not_publish`, `measure_whole_file_refuses_a_descriptor_that_changed_before_the_stream` and `tests/artifact_strata_adapter.rs` `the_native_index_maps_to_the_same_view_schema` |

### Requirement: Absent component tables are declared dependencies, not inferred omissions
<!-- id: product-core-05 -->

For an artifact whose tensor table lacks a component the graph may require, the engine SHALL record the absence as an explicit dependency state, SHALL NOT infer that the missing tables are optional, scrap or supplied by a nearby file, and SHALL bind a companion set only when a manifest proves its shard index, tensor names, shapes, dtypes and identity against the base. A companion the base requires but no manifest supplies SHALL fail ingest closed.

#### Scenario: Absent tables with no proven companion
- **WHEN** the DeepSeek 3-shard set (1,042 tensors, corrected sum 116,838,698,912 B) presents `engram_gate` and `engram_kv` but no `engram_embd` table, and no manifest proves the component optional or supplied
- **THEN** ingest records the artifact as dependency-unknown and does not admit it as a complete executable base, even though all three shards are present

#### Scenario: Proven external companion
- **WHEN** a manifest binds the 2-of-5 set's `blk.1` and `blk.14` `engram_embd` tables to the base by index, tensor name, shape, dtype and identity
- **THEN** the companion is admitted as an external part of that artifact and the combined view is checked as one identity, while the 2-of-5 set alone is still rejected as a base

#### Scenario: Missing or unproven required companion
- **WHEN** the base requires a companion and it is absent, unpaired or fails its check
- **THEN** ingest fails closed before any tensor is read for the run, names the base identity and the missing or mismatched component, and does not discard the unpaired companion as scrap

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-05 | RECORD | `src/artifact/mod.rs`, `openspec/changes/product-core/design.md` | `tests/artifact_lifecycle.rs` `an_absent_required_component_records_dependency_unknown_and_fails_closed`, `the_unproven_companion_set_is_not_a_base_and_is_never_scrap`, `a_proven_multi_part_companion_is_admitted_as_one_identity`, `a_companion_with_the_wrong_expected_index_is_refused`, `a_required_companion_with_no_manifest_fails_before_staging` and `a_sidecar_is_a_view_reference_not_a_runtime_dependency` |
