# Traceability

Source review only. Every requirement is named by its exact heading in
`specs/cpu-verifier-replay/spec.md`.

| Requirement (exact heading) | Recovered source | Named test / evidence | Status |
| --- | --- | --- | --- |
| Verifier-confirmed greedy emission | PR2 `src/smollm2/speculative.rs` (`generate_speculative`, `confirm`), `src/lib.rs` `generate_with` for stop precedence; PR1 `design.md` | `tests/smollm2_speculative.rs::speculative_decoding_is_output_equivalent_to_greedy_and_the_oracle`; required regression `speculative_token_cap_precedes_bonus_eos` is absent from PR2 | source review; stop-order defect recorded, not re-run |
| Transactional and per-request-isolated state | PR2 `speculative.rs` (`forward_block`, `rollback`, `trim`), `src/smollm2/batch.rs`; PR1 `design.md` | `prompt_lookup_never_copies_the_suffix`, `confirm_stops_at_the_first_disagreement`, `trim_keeps_the_accepted_prefix_only`, `batched_decode_matches_sequential_ids_on_the_pinned_checkpoint`, `batched_stop_priority_matches_the_shared_runtime` | source review; not re-run |
| Independent exactness gates | PR2 `scripts/smollm2-oracle.py`, `scripts/check-smollm2-speculative.sh`, `scripts/check-smollm2-batching.sh`; PR1 `spec.md` | baseline `tests/smollm2.rs`; QA `docs/qa/2026-12-24-smollm2-batching.md`; no execution is recorded for this package | source review; not re-run |
| Evidence separated from observation | PR2 `tests/smollm2_bench.rs`, `scripts/bench-smollm2.sh`, `src/bank_ceiling.rs`, `tests/bank_ceiling.rs`, `scripts/check-bank-ceiling.sh`; PR1 `docs/qa/2026-12-24-smollm2-bank-ceiling.md` (drop-bank, kept separate) | `bench_raw_samples_with_peak_rss_and_batch_dimension`, `sample_schema_is_one_json_object_per_line`, `memory_snapshot_is_self_consistent`; 15 bank tests including `ceiling_is_absent_when_even_eight_bits_misses_the_budget` and `a_partial_forward_can_never_finish` | source review; not re-run |

## Pins
PR1 `3614cc4b973120b9315d75fd5e964e48d39eb78e`
(`openspec/changes/speculative-cpu-verifier/{proposal,design,tasks}.md`,
`specs/speculative-cpu-verifier/spec.md`). PR2
`5ae33acae0270b97c8da6d4e6f441541a709b685`, source commit
`1ee096d8e685f5eacebc09af0e607bdf87cac447`; the PR2 tree adds the paths above
plus `tests/smollm2_batching.rs`, `tests/smollm2_bench.rs`,
`scripts/{bench-smollm2.sh,check-smollm2-speculative.sh,check-smollm2-batching.sh,check-bank-ceiling.sh,bank-ceiling-prompts.txt}`.
Main `461c9ca` has only `src/smollm2.rs` and `tests/smollm2.rs`.

PR2 recorded its oracle environment as Python 3.14.10, torch 2.9.0+cpu,
transformers 4.57.6 and tokenizers 0.22.2. That is a recorded pin, not a run
here; a future gate must default `PYTHON` to `python3` when unset or empty and
write the versions it actually used, rather than reuse this line.

## Gate gaps
No gate ran for this package. The 498 passed / 106 ignored and strict-validate
41/41 figures are historical: `docs/qa/automated-runs/2026-12-24-item-39-recheck-10.md`
records them at head `454145e` on that queue branch, not at PR2's tree or source
commit. They are not a gate result for this package and are not copied forward.
A future port needs its own compile, test and exactness gates at its own head.

PR2's `generate_speculative` tests the bonus target for EOS before
`out.len() == max_new`. The future port must apply the shared order (token cap,
context room, EOS) and pass `speculative_token_cap_precedes_bonus_eos`; until
then the recovered stop behavior is not exact.

Checkpoint and oracle are environment inputs (`RUSTILIO_SMOLLM2_DIR`,
`RUSTILIO_SMOLLM2_ORACLE`); absent inputs are `NOT_RUN`, and no local checkpoint
is presumed. CUDA, drivers, devices, services and dense packs stay out of scope;
ceiling targets are `NOT_RUN` with named missing-pack blockers. DevGate/RedEye
and central traceability are not claimed.

Recorded observations from source review, not re-run: batch IDs exact at B=1..16
versus sequential and oracle; forced-wrong valid drafts 8 drafted / 0 accepted /
3 rollbacks; lookup 3 drafted / 3 accepted; quantize-bank ceiling 0.02 none,
0.3 to 8-bit, 1.0 to 6-bit with layer 0 deciding; benchmark spread 8.8% at B=16
and isolated medians moved 5.8%. The separate PR1 drop-bank oracle reported
mean residual ratios 0.545, 0.667 and 0.803 for 3, 2 and 1 of 6 banks retained
respectively. The budget labels were rounded to whole banks. This is not a
quantize-bank result.

## Linked P phases
Candidate input only: P1.2 CPU reference, P3.1b benchmark cells, P3.2b counters,
P4.1 packed operators (quantize-bank ceiling), and the P6.2b speculative
verifier-only differential (`product-release/sprints/02-expansion-qualification.md`,
`local-inference-2026/tasks.md` item 13.4; acceptance is not quality).
Measurement rules stay owned by `openspec/changes/product-measurement`; packing
rules by `openspec/changes/product-efficiency`.
