# Tasks (proposed; nothing here is executed)

Each item names the code, test or gate a future implementation change must add.
A box is checked only after a recorded execution on that head; none is checked
here.

## 1. Pin and re-read
- [ ] Keep PR1 `3614cc4b973120b9315d75fd5e964e48d39eb78e`, PR2 `5ae33acae0270b97c8da6d4e6f441541a709b685` with source `1ee096d8e685f5eacebc09af0e607bdf87cac447`, and main `461c9ca`; label every claim source review versus fresh gate.
- [ ] Confirm main still lacks the sources and record the checkpoint and oracle as environment inputs (`RUSTILIO_SMOLLM2_DIR`, `RUSTILIO_SMOLLM2_ORACLE`) that may be absent, never a presumed local path.

## 2. Verifier seam (feature-gated, disabled by default)
- [ ] Add `DraftSource`, `PromptLookup` and `generate_speculative` behind the existing `smollm2` feature; keep default features and `Runtime::generate_prepared` unchanged.
- [ ] Implement one-forward block verification: lowest-ID tie-break, accepted prefix, bonus token, anchor-reserving cap `(max_new - out).min(room - out - 1)`.
- [ ] Snapshot per-layer KV and position, then roll back to `anchor + accepted` before appending any accepted token. Add `trim_keeps_the_accepted_prefix_only` and `confirm_stops_at_the_first_disagreement`.
- [ ] Poison a failed block: mark the session failed; `validate` and `rollback` refuse it. Add a test that a failed block publishes nothing and a fresh session replay equals uninterrupted greedy.

## 3. Stop-order correction and regressions
- [ ] Apply the decision order token cap, context room, then EOS after accepted drafts and at an accepted-draft EOS; never append EOS.
- [ ] Add `speculative_token_cap_precedes_bonus_eos`: an accepted non-EOS draft reaches `max_new`, the bonus argmax is EOS; assert `Stop::TokenLimit`, tokens equal `Runtime::generate_prepared`, no EOS token and no bonus.
- [ ] Add `speculative_token_cap_precedes_accepted_eos`: non-EOS accepted tokens fill `max_new` immediately before an accepted EOS; assert `TokenLimit`, not `Eos`.
- [ ] Drive both regressions with a scripted in-memory session and drafter so they need no checkpoint; keep the pinned-checkpoint equivalence test separate.

## 4. Exact-case matrix and isolation
- [ ] Prompts: prose, copy-heavy and no-match; compare exact IDs, text and stop with `Runtime::generate_prepared` and the FP32 oracle.
- [ ] Negatives: forced-wrong **valid** drafts equal the baseline with accepted 0 and rollbacks greater than 0; all-rejected; EOS-in-draft; token cap; out-of-vocabulary returns `Error::Request` before model work.
- [ ] Confirmed plan: every planned token accepted with rejected rounds and rollbacks at 0.
- [ ] Batch isolation: `batched_decode_matches_sequential_ids_on_the_pinned_checkpoint` and `batched_stop_priority_matches_the_shared_runtime`; left-padding, real-token rope positions, one visible padding column, reported filler cost.
- [ ] Record for each case the exact test name, command, case or assertion count and result; a missing test or execution is a gap.

## 5. Oracle and benchmark gate
- [ ] `check-smollm2-speculative.sh` and `bench-smollm2.sh`: default `PYTHON` to `python3` when unset or empty (`${PYTHON:-python3}`) and write `environment.txt` with the python, torch, transformers and tokenizers versions.
- [ ] Oracle first: regenerate `smollm2-oracle.py`, compare IDs, stop and text, and create raw samples only after correctness passes.
- [ ] JSONL schema: one object per repetition per width with batch, rep, threads, rows/columns, padding, `kv_bytes`, milliseconds, `ratio`, `vm_hwm_mib` and labelled RSS snapshots; timing never asserts.
- [ ] Treat an absent checkpoint or oracle as `NOT_RUN` with the environment variable named; perform no download.

## 6. Accounting and ceiling
- [ ] Report `E[N]`, accepted/rejected/rollback counts, verifier forwards and bytes per emitted token apart from wall samples; keep flat and negative results unchanged.
- [ ] Quantize-bank ceiling: keep all widths `{2,3,4,5,6,8}`, retain the non-monotone caveat, let the worst layer decide, and fail closed; cover the 15 named tests including `ceiling_is_absent_when_even_eight_bits_misses_the_budget` and `a_partial_forward_can_never_finish`.
- [ ] Keep the PR1 drop-bank oracle separate from the PR2 quantize-bank probe; neither is a target-pack result, and target packs stay `NOT_RUN` with the missing pack named.
