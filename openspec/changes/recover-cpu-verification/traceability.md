# Traceability

Source review only. Every requirement is named by its exact heading in
`specs/cpu-verifier-replay/spec.md`.

Every cited path is checked at HEAD
`3d0d44fbf1f2759b8c5a9bc2e020f9549640d8b9`. A path present at this head is kept
without annotation; a path that exists only in the PR1/PR2 tree and is absent
here is marked `GAP: absent at HEAD` — an absence record, never a proof, and any
observation resting on it is labelled unverified rather than a pass. The PR1 and
PR2 objects themselves do not resolve in this checkout (`git cat-file -e` fails
locally).

| Requirement (exact heading) | Recovered source | Named test / evidence | Status |
| --- | --- | --- | --- |
| Verifier-confirmed greedy emission | PR2 `src/smollm2/speculative.rs` (`generate_speculative`, `confirm`) [GAP: absent at HEAD], `src/lib.rs` `generate_with` for stop precedence [present at HEAD]; PR1 `design.md` [GAP: absent at HEAD] | `tests/smollm2_speculative.rs::speculative_decoding_is_output_equivalent_to_greedy_and_the_oracle` [GAP: absent at HEAD]; required regression `speculative_token_cap_precedes_bonus_eos` is absent from PR2 | source review; stop-order defect recorded, not re-run; evidence files absent at HEAD |
| Transactional and per-request-isolated state | PR2 `speculative.rs` (`forward_block`, `rollback`, `trim`) [GAP: absent at HEAD], `src/smollm2/batch.rs` [GAP: absent at HEAD]; PR1 `design.md` [GAP: absent at HEAD] | `prompt_lookup_never_copies_the_suffix`, `confirm_stops_at_the_first_disagreement`, `trim_keeps_the_accepted_prefix_only`, `batched_decode_matches_sequential_ids_on_the_pinned_checkpoint`, `batched_stop_priority_matches_the_shared_runtime` [all GAP: absent at HEAD] | source review; not re-run; tests absent at HEAD |
| Independent exactness gates | PR2 `scripts/smollm2-oracle.py` [present at HEAD], `scripts/check-smollm2-speculative.sh` [GAP: absent at HEAD], `scripts/check-smollm2-batching.sh` [GAP: absent at HEAD]; PR1 `spec.md` [GAP: absent at HEAD] | baseline `tests/smollm2.rs` [present at HEAD]; QA `docs/qa/2026-12-24-smollm2-batching.md` [GAP: absent at HEAD]; no execution is recorded for this package | source review; not re-run; QA doc absent at HEAD |
| Evidence separated from observation | PR2 `tests/smollm2_bench.rs` [GAP: absent at HEAD], `scripts/bench-smollm2.sh` [GAP: absent at HEAD], `src/bank_ceiling.rs` [GAP: absent at HEAD], `tests/bank_ceiling.rs` [GAP: absent at HEAD], `scripts/check-bank-ceiling.sh` [GAP: absent at HEAD]; PR1 `docs/qa/2026-12-24-smollm2-bank-ceiling.md` (drop-bank, kept separate) [GAP: absent at HEAD] | `bench_raw_samples_with_peak_rss_and_batch_dimension`, `sample_schema_is_one_json_object_per_line`, `memory_snapshot_is_self_consistent`; 15 bank tests including `ceiling_is_absent_when_even_eight_bits_misses_the_budget` and `a_partial_forward_can_never_finish` [all GAP: absent at HEAD] | source review; not re-run; evidence files absent at HEAD |

## Pins
PR1 `3614cc4b973120b9315d75fd5e964e48d39eb78e`
(`openspec/changes/speculative-cpu-verifier/{proposal,design,tasks}.md`,
`specs/speculative-cpu-verifier/spec.md`). PR2
`5ae33acae0270b97c8da6d4e6f441541a709b685`, source commit
`1ee096d8e685f5eacebc09af0e607bdf87cac447`; the PR2 tree adds the paths above
plus `tests/smollm2_batching.rs`, `tests/smollm2_bench.rs`,
`scripts/{bench-smollm2.sh,check-smollm2-speculative.sh,check-smollm2-batching.sh,check-bank-ceiling.sh,bank-ceiling-prompts.txt}`.
Main `461c9ca` has only `src/smollm2.rs` and `tests/smollm2.rs`.

GAP at HEAD `3d0d44fbf1f2759b8c5a9bc2e020f9549640d8b9`: the PR1 and PR2 objects
named above do not resolve in this checkout (`git cat-file -e` fails locally),
so those three SHAs are recorded provenance only, not locally verifiable. Every
PR2-tree path added by that tree — `src/smollm2/speculative.rs`,
`src/smollm2/batch.rs`, `src/bank_ceiling.rs`, `tests/smollm2_speculative.rs`,
`tests/smollm2_batching.rs`, `tests/smollm2_bench.rs`, `tests/bank_ceiling.rs`,
`scripts/bench-smollm2.sh`, `scripts/check-smollm2-speculative.sh`,
`scripts/check-smollm2-batching.sh`, `scripts/check-bank-ceiling.sh` and
`scripts/bank-ceiling-prompts.txt` — and the two PR1 QA records
(`docs/qa/2026-12-24-smollm2-bank-ceiling.md`,
`docs/qa/2026-12-24-smollm2-batching.md`) are absent at this head. This is an
absence record, not a proof: no gate result, exactness claim or test observation
below rests on any of these files as present evidence.

PR2 recorded its oracle environment as Python 3.14.10, torch 2.9.0+cpu,
transformers 4.57.6 and tokenizers 0.22.2. That is a recorded pin, not a run
here; a future gate must default `PYTHON` to `python3` when unset or empty and
write the versions it actually used, rather than reuse this line.

## Gate gaps
No gate ran for this package. The 498 passed / 106 ignored and strict-validate
41/41 figures are historical: `docs/qa/automated-runs/2026-12-24-item-39-recheck-10.md`
records them at head `454145e` on that queue branch, not at PR2's tree or source
commit. That record is itself a GAP: absent at HEAD
`3d0d44f`, so even the historical figures are unverified here. They are not a
gate result for this package and are not copied forward. A future port needs its
own compile, test and exactness gates at its own head.

PR2's `generate_speculative` tests the bonus target for EOS before
`out.len() == max_new`. The future port must apply the shared order (token cap,
context room, EOS) and pass `speculative_token_cap_precedes_bonus_eos`; until
then the recovered stop behavior is not exact.

Checkpoint and oracle are environment inputs (`RUSTILIO_SMOLLM2_DIR`,
`RUSTILIO_SMOLLM2_ORACLE`); absent inputs are `NOT_RUN`, and no local checkpoint
is presumed. CUDA, drivers, devices, services and dense packs stay out of scope;
ceiling targets are `NOT_RUN` with named missing-pack blockers. DevGate/RedEye
and central traceability are not claimed.

Recorded observations from PR2-tree sources absent at HEAD, so unverified here
and not a pass: batch IDs exact at B=1..16 versus sequential and oracle;
forced-wrong valid drafts 8 drafted / 0 accepted / 3 rollbacks; lookup 3 drafted
/ 3 accepted; quantize-bank ceiling 0.02 none, 0.3 to 8-bit, 1.0 to 6-bit with
layer 0 deciding; benchmark spread 8.8% at B=16 and isolated medians moved 5.8%.
The separate PR1 drop-bank oracle reported mean residual ratios 0.545, 0.667 and
0.803 for 3, 2 and 1 of 6 banks retained respectively; its source is also absent
at HEAD. The budget labels were rounded to whole banks. This is not a
quantize-bank result.

## Linked P phases
Candidate input only: P1.2 CPU reference, P3.1b benchmark cells, P3.2b counters,
P4.1 packed operators (quantize-bank ceiling), and the P6.2b speculative
verifier-only differential (`product-release/sprints/02-expansion-qualification.md`,
`local-inference-2026/tasks.md` item 13.4; acceptance is not quality).
Measurement rules stay owned by `openspec/changes/product-measurement`; packing
rules by `openspec/changes/product-efficiency`.
