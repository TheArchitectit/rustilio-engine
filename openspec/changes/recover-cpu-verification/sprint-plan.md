# Sprint plan — recover CPU verification (proposed)

**State:** proposed, documentation only. No branch, source port, model read,
test, download, CI or hardware action is authorized by this package.
**Queue:** [`tasks.md`](tasks.md). **Spec:**
[`specs/cpu-verifier-replay/spec.md`](specs/cpu-verifier-replay/spec.md).

| Substep | Concrete work | Depends on | Exit |
| --- | --- | --- | --- |
| V1 | Pin PR1/PR2/main, inventory paths, label source review, and record checkpoint and oracle as absent-able inputs | none | traceability complete; no source copied |
| V2 | Implement the feature-gated `generate_speculative`/`PromptLookup` seam with rollback before emission and a poisoned failed session; add `confirm`, `trim` and failure-replay unit tests | V1 | named unit tests pass at the future head |
| V3 | Correct the stop order to token cap, context room, then EOS; add `speculative_token_cap_precedes_bonus_eos` and `speculative_token_cap_precedes_accepted_eos` on a scripted session | V2 | both regressions pass without a checkpoint |
| V4 | Build the exact-case matrix: baseline and oracle equivalence, forced-wrong valid drafts, all-rejected, EOS-in-draft, cap, out-of-vocabulary, and batch isolation | V3 | every case has an exact named execution and count |
| V5 | Build the oracle and benchmark gate with `${PYTHON:-python3}`, recorded interpreter versions, oracle-first ordering, JSONL schema and non-asserting timing | V4 | absent inputs are `NOT_RUN` with the variable named |
| V6 | Account for `E[N]`, counters and bytes; keep quantize banks separate from the PR1 drop banks; leave target packs `NOT_RUN` | V5 | no product claim; separation explicit |
| V7 | Owner review; if approved, file a separate implementation change | V6 | review recorded; no runtime change here |

## Future implementation gates (not run here)
Compile and test the ported head; compare exact IDs, text and stop with the
baseline and the independent FP32 oracle; require a recorded execution of each
named test with its case or assertion count. A benchmark passes on ID equality,
never duration. A missing checkpoint, oracle, pack or device is `NOT_RUN` with
its blocker named. Timing, memory and ceiling numbers stay observations until a
measurement sprint under the product-measurement contract exists.

## Stop conditions
A missing checkpoint, oracle, independent origin, exact-case parity or a
recorded named execution stops the substep; record `NOT_RUN` or `FAIL`, never
invent a result.
