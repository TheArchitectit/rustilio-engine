# PT-0004 review — local transport limits (P2.1)

**Submission reviewed:** `612f457` (final head; earlier heads `f71f29e`, `455b1a7`,
`0b69986`, `b3e5744`, `44aa643` were reviewed and their findings carried forward)
**Verdict:** ACCEPT
**Reviewer independence:** reviewer was not the partition holder and did not edit the tree

## What the review checked

The manifest and corpus against their cited source lines; every pinned value
against `src/local_chat_api.rs`, `src/qwen36_generate.rs`, `src/qwen36_chat.rs`
and `src/local_chat_api/anthropic.rs` at the reviewed head; the requirement
restatements and the id home; and whether the evidence claims only what was run.

Gates at the head, measured by the reviewer: transport suite 28 tests OK;
tree-wide `check-product-plan.py` 59 errors, none in product-loopback; scoped
gate 0 errors; `check-openspec-sync.py` OK, 22 checked; slice partitions and
slice ledger 0 findings.

## Findings raised and their state at 612f457

| # | Severity | Finding | State |
| --- | --- | --- | --- |
| 1 | HIGH | Evidence claimed the suite checked the messages bound at `src/local_chat_api.rs:588`, which no test read and which is the `return Err(` line | Closed: pin moved to `:587`, the cited line is bound to its token in `test_http_rows_point_at_the_lines_that_carry_the_rule`, the summary names the lines the suite reads |
| 2 | MEDIUM | `bounds.messages` pinned the return line | Closed with #1 |
| 3 | MEDIUM | `http.bind`, `http.host`, `http.origin` cited a blank line, the `read_body` signature and the loopback clause | Closed: `:348`, `:435`, `:436`, all bound by the new test |
| 4 | MEDIUM | `docs/review-2026/gaps.md` still cited a ceiling of 32 at the wrong line | Closed: both lines cite `:27` and state 96 with the observation dated |
| 5 | HIGH | The `orev-ruling-bindings` id home for `chat-api-02` still stated 1 to 32 | Closed: states 1 to 96 in both places with a dated correction note; D1 names it |
| 6 | MEDIUM | Evidence counts 27/345 against a 28/346 suite | Closed: table updated, suite re-captured at the stated head |
| 7 | LOW | `http.method`, `http.request_framing` and the `?beta=true` form cited return or brace lines | Closed: `:453`, `:475`, `anthropic.rs:127`, each bound in the suite |
| 8 | LOW | Evidence files named no head or an older head | Closed: both carry the full captured head |
| 9 | LOW | The correction record's counts, its old-line mapping, and two adjacent gap citations were stale | Closed |

## Reviewer's closing observations, not findings

The evidence head stamps name the head the gates and suite were run at, which
precedes the commit that writes them into the file; the results hold for the
final head because the later commits change only records. The scoped product-plan
gate reports `UNKNOWN_CHANGE` for the `orev-ruling-bindings` package; that is a
plan-map registration gap present on main, not introduced by this partition.

## What the accepted change does not claim

The 59 tree-wide product-plan errors and the package registration gap are
pre-existing and remain. No cargo test, no client-matrix execution and no
measurement ran in this partition; those rows stay `NOT_RUN` with their owners
and expiry.
