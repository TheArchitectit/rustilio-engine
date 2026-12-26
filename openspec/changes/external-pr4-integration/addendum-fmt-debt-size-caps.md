# Addendum: rustfmt call-wrapping versus the two hard size caps

Date: 2026-12-26. Package: external-pr4-integration. Affects:
`src/local_chat_api.rs` (hard 1150), `tests/preflight.rs` (hard 500), plus the
two modules the fix adds: `src/local_chat_http.rs` and
`tests/common/preflight_doubles.rs`.

## Issue

The tree-wide rustfmt commit `0de3b73` (the fix that closed the pre-existing
17-diff fmt debt) re-wrapped call sites aggressively and pushed both capped
files over their hard limits:

| File | before | after `0de3b73` | hard |
| --- | --- | --- | --- |
| `src/local_chat_api.rs` | 1150 | 1153 | 1150 |
| `tests/preflight.rs` | 493 | 515 | 500 |

`regression_check.py --pre-commit` at the record commit exited 1: "OVER HARD
LIMIT … 2 over hard limit (blocks commit)". The post-commit audit of
`fc5c09d`/`0de3b73`/`7140fab` confirmed both as HIGH findings.

The prior addendum (`addendum-fmt-debt-multiarg-asserts.md`) landed
`src/local_chat_api.rs` at *exactly* 1150/1150 — zero headroom, measured
before the tree-wide pass. Its own ruling ("the vertical form cannot land …
raising the override would waive a red gate") applies to this regression too:
the caps stay, the override is not raised.

One incorrect fix attempt is recorded so the class is documented: rewriting
the long fully-qualified call sites as single lines round-trips through
`rustfmt` back to the wrapped form (`fn_call_width` = 60 re-splits them), so
line-level tightening at those sites is not a fixpoint. A binding-extract
helper form is a fixpoint and is retained where it reads better (Ruling item
3); the cap is held by the structural moves alone.

## Ruling (structural split; no red gate is waived)

1. **`src/local_chat_api.rs`** — the HTTP response assembly block
   (`JsonResponse`, `respond`, `respond_with_id`, `failure_description`,
   `failed`, `error`, `finish_reason`, `usage`, `header`, `one_header`, all
   `pub(crate)`) moves to a new `src/local_chat_http.rs`, declared in
   `src/lib.rs` under the same `#[cfg(feature = "local-chat-api")]` gate. The
   API module re-imports them under the same names, so no caller changes.
2. **`tests/preflight.rs`** — the injected doubles (`Fake` over
   `ProbeSources`, `FakeNvrtc` over `NvrtcSources`, and the `PROC_VERSION`
   path constant) move to a new `tests/common/preflight_doubles.rs`, pulled in
   with `#[path]` from the integration test. The compile double still never
   returns a canned `Ok` (D-REV-2) and the probe double answers only from the
   test's fixture, unchanged; the module now carries a `// spec: drv-pf-…`
   marker block so the proof ledger hashes it (without one, the split would
   leave the fail-closed doubles outside every bound source).
3. **`tests/preflight.rs` parsed-env call sites** — the three long
   `Ok("…".into())` arguments become `asserted("…")`, a one-line
   binding-extract helper (`fn asserted` in `tests/preflight.rs`, measured
   91-93 at 34cd629). `rustfmt` keeps this form; it is fixpoint-safe and costs
   3 lines the file does not need to spare, so the helper line and its call
   sites are the readability half of the ruling, documented here so the landed
   code is not mistaken for an abandoned attempt.

Measured after the split (at 34cd629): `src/local_chat_api.rs` **1066/1150**,
`src/local_chat_http.rs` **107**, `tests/preflight.rs` **432/500**,
`tests/common/preflight_doubles.rs` **105**. The record commits that follow
add header lines to the two test files; their landed counts are whatever those
edits leave, and `regression_check.py --pre-commit` (0 over hard limit) is the
authority, not these figures. The full matrix is unchanged at
77 passed / 0 failed / 2 ignored (the lib target 32 passed / 1 ignored with
`local-chat-api`), both clippy forms clean, fmt clean, and
`regression_check.py --pre-commit` reports 0 over hard limit over the repair
change set.

## Consequence for the record

The multi-arg-assert addendum's "exactly 1150/1150" statement describes the
state it landed, not a durable ceiling: any future tree-wide rustfmt pass on
this file must re-measure and split again rather than assume headroom. The
1150 override entry in `.guardrails/scope.json` keeps its existing reason and
is not edited by this addendum.
