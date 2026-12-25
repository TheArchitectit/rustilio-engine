# Design — recovered CPU verification seam

Pinned SmolLM2-135M-Instruct, CPU, greedy only, on the
`PreparedModel`/`ModelSession` boundary. Recovered from PR2 sources; this
package adds no code.

## Verify and rollback
One causal forward over `[anchor, drafts..]` per round. Compare each draft in
order with the verifier argmax using the lowest-ID tie-break; emit through the
accepted prefix plus the verifier token at the first mismatch, rejecting the
rest. If all match, emit the bonus argmax from the last position. No drafted
token is emitted without verifier agreement. Snapshot per-layer KV lengths and
position, then roll back each cache to the accepted length before any accepted
token is appended. The rejected suffix is never emitted.

## Stop order (mirror `src/lib.rs` `generate_with`)
`Runtime::generate_prepared` decides stops in a fixed order: a token cap reached
by an appended token yields `TokenLimit`; otherwise a full context at the top of
a step yields `ContextLimit`; only a candidate the request may still emit can
yield `Eos`, and EOS is never appended. The replay path must use that
precedence, not its own.

Concrete defect in PR2: `SmolLm2::generate_speculative` tests
`target == spec.eos` before `out.len() == max_new` after appending accepted
drafts. With one slot left and an accepted non-EOS draft whose bonus argmax is
EOS, it returns `Eos`; plain greedy emits the draft token, reaches the cap and
returns `TokenLimit` without inspecting the bonus. The same rule applies when an
accepted draft is itself EOS: if the non-EOS prefix already fills the cap, the
answer is `TokenLimit`, not `Eos`. PR2's tree must not be merged unchanged. The
future port must apply the decision in the order token cap, context room, then
EOS, and must carry the regressions below.

## Session failure: poisoned, not rolled back
`Session::forward_block` sets `failed = true` across a block and clears it only
on success; `validate` and `rollback` both refuse a failed session with
`Error::Request`. A failed block therefore poisons the session. No token is
published, and state is not assumed restored. Recovery is a fresh replay in a
new session, which must reproduce uninterrupted greedy output. Do not describe
the failed session as unchanged and do not retry it.

## Drafter and limits
`PromptLookup` takes the longest suffix with an earlier match ending before the
suffix starts, so it cannot copy the tokens under test; bounded lookahead, zero
proposals on no match. Out-of-vocabulary drafts fail closed as
`Error::Request`. The draft cap leaves one context slot for the verifier token:
`min(max_new - emitted, room - emitted - 1)`.
Lookup adds no second model and no weight load, but it is not free compute:
every round still pays the verifier forward and the lookup itself costs work;
only a longer accepted prefix reduces forwards per emitted token.

## Evidence and exact cases
Report rounds, drafted, accepted, rejected rounds, rollbacks, `E[N]`, verifier
forwards and bytes per emitted token. Wall time is a separate descriptive table
with thread count and raw samples, never a pass condition. Batch adds prefill
columns, padding, `kv_bytes`, `VmHWM` peak and end-of-sample RSS, labelled.
Prompts: prose, copy-heavy, no-match.

Positives: baseline equivalence and a confirmed plan that is accepted in full.
Negatives: forced-wrong drafts built from valid in-vocabulary tokens (must still
match the baseline), all-rejected, EOS-in-draft, a token cap reached by an
accepted non-EOS draft whose bonus would be EOS (must be `TokenLimit`), and an
out-of-vocabulary draft (must be `Error::Request`). Compare IDs, text and stop
with the baseline and an independent offline FP32 Transformers oracle.

Batch rows stay isolated: left-padding, rope counting real tokens, a mask
hiding padding but leaving each padding query one visible column, and reported
filler cost.

The benchmark and gate default `PYTHON` to `python3` when unset or empty
(`${PYTHON:-python3}`), write the interpreter and library versions to
`environment.txt`, run the oracle before any timing sample, and never assert on
duration.

## Bank ceiling: drop banks and quantize banks are different
Keep two experiments apart:

- PR1-era drop-bank oracle (`docs/qa/2026-12-24-smollm2-bank-ceiling.md`)
  selects the top-R whole 256-value banks by output norm and measures lost FFN
  norm; it reports mean residual ratios 0.545, 0.667 and 0.803 when keeping
  3, 2 and 1 of 6 banks respectively. This argues against that routing on
  SmolLM2, not a packed-width ceiling.
- PR2 quantize-bank harness (`src/bank_ceiling.rs`) probes per-bank symmetric
  absmax widths `{2,3,4,5,6,8}` and reports
  `||ffn_down * (bank_q - bank)|| / ||residual||` against the exact FP32 ratio.
  Every candidate is kept because the signed sum is not monotone; unobserved or
  unbalanced layers fail closed.

Neither result transfers to the target 27B/30B packs; those remain `NOT_RUN`
with the missing pack named.

## Tradeoffs and rollback
Gain is traffic per token only; CPU compute may dominate, so flat is valid and
no speed claim is allowed. Lookup drafting loads no second model but is not free
compute. Rollback is model-shape sensitive and must be rechecked; a recurrent
model needs a full state copy or is refused. If dropped, remove this change.
