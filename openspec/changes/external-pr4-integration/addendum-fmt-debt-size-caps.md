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

Two incorrect fix attempts are recorded so the class is documented: rewriting
call sites to single lines and an `asserted()` helper both round-trip through
`rustfmt` back to the wrapped form (`fn_call_width` = 60 re-splits them), so
line-level tightening is not a fixpoint. Only a structural move is.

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
   with `#[path]` from the integration test. Both doubles still inject
   failures and refusals only — no canned `Ok` (D-REV-2), unchanged.

Measured after the split: `src/local_chat_api.rs` **1066/1150**,
`src/local_chat_http.rs` **107**, `tests/preflight.rs` **432/500**,
`tests/common/preflight_doubles.rs` **105**. The full matrix is unchanged at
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
