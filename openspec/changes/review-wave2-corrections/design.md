# Design

This package applies the independent review of the `d76f2f7` wave. It changes
no requirement and carries no spec delta: each defect is either a prose
statement the code contradicts or an implementation that disagrees with
requirement text already in the tree.

## No delta, and why

The release behaviour in play is `alpha-rel-03`, whose second closing sentence
reads "any over-limit release there is recorded as a labelled overdue-recovery
notice", and whose scenario counts "more counted changes than the limit". The
id lives in `orev-ruling-bindings` — one id, one home — so a second delta here
would duplicate the requirement text and split its proof binding. The token
budget rule is `chat-api-02`, likewise already homed. Where the requirement is
right and the code or the test is thin, the fix is code and test, recorded
here, not a new requirement.

## D4 — strict comparison at the boundary

`recovered()` iterated closed releases with `release.count >= limit`. The
window that consults a limit of five and uses exactly five changes is
compliant; the notice exists for the window that could not be stopped in time
and was closed over the limit. With `>=`, every window cut exactly at the
limit emits "recovered an overrun" — true of `v0.1.0-alpha.3`,
`v0.1.0-alpha.5` and `v0.1.0-alpha.6`, each `count=5 limit=5` — which makes
the notice meaningless
where it should be rare and alarming. The fix is one comparison, `count >
limit`. The boundary test tags a two-change window under `max_changes: 2` and
asserts PASS plus the absence of the notice; the over-limit test beside it
keeps the positive case. Both drive the real gate through synthetic git
fixtures.

## D5 — the acceptance scenario gets assertions

The bound Rust test sets `both["max_tokens"] = json!(99)` and asserts the 400
`invalid_token_budget` rejection. The requirement's second scenario also
promises that one valid budget, or both spellings with the same value, is
accepted and used. The test now sends `max_tokens` alone and an equal
`max_completion_tokens`/`max_tokens` pair through the loopback wire and
asserts 200 plus the budget-1 usage. The fixture call counter moves from 3 to
5 and from 6 to 8 accordingly. The test is `NOT_RUN` while heavy builds are
paused; nothing here claims it ran.

## D1 and D3 — driver docs

`src/main.rs:92` prints `CUDA {description}` today; `:106` prints the FP32
matvec metric and did so at the review pin `188dfde`. The driver-detail line
the integration design samples (`driver detail: NVRM version: …`) has no
implementation (`grep "driver detail" src/` is empty), so the design's "two
added `println!`s" describes planned output. Both documents now say planned and
drop the `:106` anchor. GAP-DOC-01's Location also cited
`04-ci-runner-infra.md:178`; the literal sits at `:181`.

## D2 — a tagged README is not rewritten

The `v0.1.0-alpha.6` note says window #6 was "two documentation gaps and one
audit pass, no code change". The window's five tracked changes include
`a5b8f38` (self-defeating single-export test) and `fd1fca9` (interposer-test
move with the GAP-DOC-02 re-derivation), plus GAP-DOC-02 itself. The tag pins
that text and the rule forbids rewriting it. The dated record
`docs/review-2026/corrections-2026-12-25.md` states the true window contents,
and the `v0.1.0-alpha.7` note will describe window #6 correctly.

## Evidence

Measured: `python3 -B tests/test_release.py` (34 tests OK, 2026-12-25) with the
new boundary test. The test is discriminating, not decorative: run against the
pre-fix comparison it fails with "'recovered an overrun' unexpectedly found in
'PASS … WARNING: release v0.1.0-alpha.1 recovered an overrun: window count=2
reached limit=2'", and it passes against `count > limit`. Inspected: every prose correction against the code at HEAD.
`NOT_RUN(builds paused)`: every cargo row, including the strengthened Rust
test. No tick is made here; the post-commit audit owns every tick.
