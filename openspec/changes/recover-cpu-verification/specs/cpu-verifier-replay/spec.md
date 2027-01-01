# cpu-verifier-replay — spec delta (proposed)

## ADDED Requirements

### Requirement: Verifier-confirmed greedy emission
<!-- id: recover-cpu-verification-01 -->

The replay path SHALL emit only tokens confirmed by the verifier argmax, SHALL keep the longest matching draft prefix, and SHALL discard the rejected suffix before emitting the verifier token at the first disagreement, subject to stop checks. It SHALL apply the shared greedy stop precedence: a token or context cap reached at a position is decided before an EOS candidate at that position, and EOS is never emitted.

#### Scenario: rejected suffix
- **WHEN** a draft token disagrees with the verifier argmax
- **THEN** the verifier token is emitted and every later draft token and its KV state are discarded, with no drafted token emitted on trust
#### Scenario: accepted prefix exhausts the token cap
- **WHEN** accepted non-EOS drafts reach `max_new` and the next verifier token would be EOS
- **THEN** the run returns `TokenLimit` with the same tokens as plain greedy, appends no bonus token and inspects no EOS
#### Scenario: EOS or limit mid-block
- **WHEN** a confirmed draft is EOS, or a context or token limit is reached mid-block
- **THEN** generation stops with the shared stop reason, no EOS or post-limit token is emitted, and the emitted tokens equal uninterrupted greedy

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-cpu-verification-01 | RECORD | `src/smollm2/speculative.rs` | `tests/smollm2_speculative.rs` `speculative_decoding_is_output_equivalent_to_greedy_and_the_oracle` (longest confirmed prefix kept, the rejected suffix rolled back, the emitted tokens equal greedy, the forced-wrong draft still yields baseline) - #[ignore], needs the pinned checkpoint and the generated oracle, so NOT_RUN in CI |

### Requirement: Transactional and per-request-isolated state
<!-- id: recover-cpu-verification-02 -->

A failed block SHALL publish no partial output, SHALL leave the session failed rather than restored, and SHALL NOT be retried on that session; recovery SHALL be a fresh replay that matches uninterrupted greedy generation. A rejected suffix SHALL be rolled back before any accepted token is appended. Every request in a group SHALL keep its own positions, mask and output.

#### Scenario: late failure
- **WHEN** a block read or verification fails after partial work
- **THEN** no token is published, the session remains failed and is neither rolled back nor reused, and a fresh replay matches uninterrupted greedy generation
#### Scenario: uneven batch rows
- **WHEN** independent requests of different lengths share a forward pass
- **THEN** each row's IDs, stop and text equal its single-request run, padding is masked with one visible column per padding query, and discarded filler work is reported

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-cpu-verification-02 | RECORD | `src/smollm2/speculative.rs`, `src/smollm2/batch.rs` | `tests/smollm2_speculative.rs` `speculative_decoding_is_output_equivalent_to_greedy_and_the_oracle` (a rejected suffix rolls back before the accepted token is appended) and `tests/smollm2_batching.rs` `batched_decode_matches_sequential_ids_on_the_pinned_checkpoint`, `batched_stop_priority_matches_the_shared_runtime` - #[ignore], needs the pinned checkpoint |

### Requirement: Independent exactness gates
<!-- id: recover-cpu-verification-03 -->

The gate SHALL compare token IDs, decoded text and stop reason with an independent reference implementation, not only the engine's own loop, and SHALL cover positive and negative cases. A forced-wrong draft of valid in-vocabulary tokens SHALL still produce baseline output; an out-of-vocabulary draft SHALL fail closed with a requested error.

#### Scenario: negative controls
- **WHEN** drafts are forced wrong with valid tokens, all rejected, out of vocabulary, or hit a cap mid-block
- **THEN** the run still matches the independent reference or fails closed for the out-of-vocabulary case, and no partial output is accepted

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-cpu-verification-03 | RECORD | `src/smollm2/speculative.rs` | `tests/smollm2_speculative.rs` `speculative_decoding_is_output_equivalent_to_greedy_and_the_oracle` compares ids, decoded text and stop against the independent oracle and covers the forced-wrong, out-of-vocabulary and confirmed-plan controls - #[ignore], needs the pinned checkpoint |

### Requirement: Coverage is evidenced by an exact named test execution
<!-- id: recover-cpu-verification-04 -->

Coverage SHALL be evidenced by an exact named test execution with its case or assertion count, not by a test's presence in the tree.

#### Scenario: nonzero named execution
- **WHEN** a case is claimed as covered
- **THEN** a recorded execution of the exact named test exists with its case or assertion count and result, and a missing test or execution is recorded as a gap rather than a pass

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-cpu-verification-04 | RECORD | `scripts/slice_partitions.py` (`evidence_findings`) | `tests/test_slice_ledger.py` `test_accept_refuses_a_selector_absent_from_its_file` and `test_accept_refuses_a_test_absent_from_the_tree` (a presence in the tree is not evidence: the named execution must resolve) |

### Requirement: Evidence separated from observation
<!-- id: recover-cpu-verification-05 -->

Reports SHALL state accepted-length accounting separately from wall-clock samples, default `PYTHON` to `python3` when unset or empty and record the interpreter and library versions, keep every bank-ceiling candidate with its exact ratio, distinguish the PR1 drop-bank oracle from the PR2 quantize-bank probe, record flat or negative results unchanged, and report absent targets or a missing checkpoint as `NOT_RUN` with named blockers.

#### Scenario: no gain
- **WHEN** lookup acceptance is zero or compute dominates
- **THEN** the result is recorded as a negative or flat finding, with no throughput or quality claim and no retuned threshold
#### Scenario: ceiling or target absent
- **WHEN** a finer quantization width worsens the projected ratio, a target pack is missing, or the checkpoint or oracle is absent
- **THEN** all quantize candidates are retained with the worst layer deciding, the drop-bank and quantize-bank results stay separate, and the target is `NOT_RUN` with its blocker named; no width is interpolated or number invented

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-cpu-verification-05 | RECORD | `openspec/changes/recover-cpu-verification/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |
