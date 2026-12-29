# PT-0005 review — request lifecycle and isolation (P2.2, SL-0008)

**Submission reviewed:** `1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f` (round-2 head; parent `07bcfd13f41533590c51fa618d819c6c03320713`, based on `7bc40b0dea4c0d82aac2149ca28f0c111ac8a57f` = origin/main). Round-1 reviewed `07bcfd13f41533590c51fa618d819c6c03320713` and rejected on one blocker; the round-2 delta `07bcfd13f41533590c51fa618d819c6c03320713..1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f` touches two files (`src/lib.rs`, `tests/request_lifecycle.rs`).
**Verdict:** PASS
**Reviewer independence:** reviewer was not the partition holder and did not edit the tree.

## What the review checked

The single-terminal contract against every exit path of `serve`/`serve_recorded`; the isolation and residue tests against a fresh per-input oracle on both graph families; cancellation at the tested boundaries and server reuse after; the slow-reader bound; the scope override and every touched file against its cap; the bind/`RUSTILIO_CHAT_BIND`/`peer_allowed`/limits/budget/unknown-field surfaces for any change; the spec markers and the absence of ticked rows. The round-2 delta was checked against the type's real use sites, not the record's words.

## Round-1 finding and its closure at 1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f

| # | Severity | Finding | State |
| --- | --- | --- | --- |
| 1 | BLOCKER | `Terminal` derived `Copy` and held `Option<Stop>` (`src/local_chat_api/lifecycle.rs:15,19`), dereferenced `*stop` (`lifecycle.rs:38`) and moved then re-borrowed `answer.stop` (`src/local_chat_api/anthropic.rs:322,333`), but `Stop` (`src/lib.rs:354`) derived only `Debug, PartialEq, Eq` — a hard compile error | Closed: `src/lib.rs:354` now `#[derive(Clone, Copy, Debug, PartialEq, Eq)]` on the fieldless unit enum `Stop` (`Eos`, `TokenLimit`, `ContextLimit`). Sound at all three sites: the deref at `lifecycle.rs:38`, and the move at `anthropic.rs:322` then borrow at `anthropic.rs:333`, now type-check. No manual `impl Clone/Copy for Stop` exists to conflict; `Copy` only relaxes prior moves, so no existing match/move site regresses |

## Round-2 delta: new defects

None. The only code change is the `Stop` derive at `src/lib.rs:354`; the rest is test comments. Comment placement between `#[test]` and the `fn` item (`tests/request_lifecycle.rs:219-221`, `275-277`) is legal Rust.

## Record claims checked against the tree

- The round-1 gaps the comments now state are honest and not overclaimed: `tests/request_lifecycle.rs:220-221` marks mid-prefill cancellation as not observable through the wire because the session API takes the whole prompt in one uninterruptible call (matches `src/graph_state/session.rs:156`); `tests/request_lifecycle.rs:276-277` names the exercised bound as the socket plus the per-frame write and says the server keeps no application buffer to grow. Neither presents an untested path as tested.
- No prior PT-0005 review record exists on the branch: `openspec/changes/product-loopback/reviews/` holds only `p21a-text-contract.md` and `p21b-limits.md`, and no `*0005*` record exists anywhere under `openspec/changes/**/reviews/`. This section is therefore the file's first content and must be landed as a new file, not appended to an existing one.

## Verified list (holds at 1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f)

- Single terminal on every exit path; the only `?` after receive is `self.server.recv()?` (`src/local_chat_api.rs:527`); each post-receipt branch terminates once — body error `:531-537`, anthropic `:541-549`, parse error `:547-550`, tools stream `:580-585`, stream `:586-590`, non-stream `:615` and `:627`; `serve_recorded` errors on a missing terminal rather than a silent 200 (`:511-518`); a rejected request records before any admission call.
- Isolation tested against per-input oracles on both graphs with `assert_ne!` on the oracles and unchanged `weights_digest` (`tests/request_isolation.rs:31-45`, `71-84`); residue compares to a fresh `state_bytes()` and fresh oracle and asserts the failed session cleared its KV, backed by the real reset at `src/graph_state/session.rs:184-196` (`tests/request_isolation.rs:92-106`, `132-142`).
- `src/local_chat_api.rs` is 1357 lines ≤ 1400 with a reasoned override naming the growth and the split follow-up (`.guardrails/scope.json:76-78`).
- No change to the mesh bind, `RUSTILIO_CHAT_BIND`, `peer_allowed`, limits manifest, budget bounds or unknown-field acceptance; no host/mesh address in the delta.
- Correct spec markers (`lifecycle.rs:1` `product-loopback-01`, `session.rs:1` `product-loopback-02`, both test files); no closure or task row ticked by the delta.

## What the accepted change does not claim

No cargo test, battery or measurement ran at review (target dir held); the compile fix is confirmed by reading the derive and its use sites, and the battery must run to make it measured. Mid-prefill cancellation and any application-level stream buffer bound remain untested, as the comments state.

VERDICT: PASS

FINDINGS: none in code; process — no PT-0005 review record exists on the branch, so land this section as a new file openspec/changes/product-loopback/reviews/pt0005-request-lifecycle.md on the claimed branch before the ledger records accept

## Holder follow-up — first battery execution and one test-input fix (holder-authored, not the independent reviewer)

The first battery at merge tip `780ef143b64c54ff88e6397dde359ce2bb3ccd2a` executed
the suite for the first time. `the_second_graph_interleaves_a_b_a_without_crossing_state`
failed at its `assert_ne!` non-vacuity guard (`tests/request_isolation.rs:73`): both
per-input oracles for prompts `[1, 2, 3]` and `[9, 8, 7]` produced `[2]`, so the
cross-contamination checks below the guard would have been vacuous. The guard did its
job and the battery was correctly red.

A probe over fourteen prompts on the same `MiniFile::small()` fixture showed the second
graph is input-sensitive on this fixture (`[2] -> [2, 2, 2, 2]`, `[8] -> [8, 8, 8, 8]`,
`[1, 2] -> []`): the defect was the test's prompt pair, not the executor or the fixture's
embedding (unit vector per token). Holder changed the two prompt literals to `[2, 8, 2]`
and `[8, 2, 8]`, whose oracles are `[2, 2, 2, 2]` and `[8, 8, 8, 8]` (the three-token
shape is kept). The battery then caught a second test defect the review could not:
the held-token asserts used `prompt + generated`, but cap-terminated generation
samples its last token without feeding it back (`src/graph_state/session.rs`
`run_generate`: `run_prefill` holds the prompt, each further sampled token is
stepped only to score the next), so the KV holds `prompt + generated - 1`. Both
asserts now state that contract with a comment. No other test line moved. The
follow-up battery at the fixed tip is the suite record for the landed head; this section
is holder-authored process record, and the independent verdict above still describes
submission `1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f`.
