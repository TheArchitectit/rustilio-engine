# Tasks

No row here is ticked by a change commit. The post-commit independent audit
owns every tick. Heavy Rust builds were paused on this host (page-cache
investigation); they have resumed and the strengthened Rust test was measured
on 2026-12-27 (base `9d4428710bf331ca5786827c2b0e24ece7e019a0`), so the rows
below record that measurement but no row may lean on a tick it did not earn.

## Driver-doc corrections (D1, D3)

- [x] Correct the GAP-DOC-01 status in `docs/review-2026/gaps.md`: the planned driver-detail print is not landed, `src/main.rs:106` is the pre-existing matvec metric, and `04-ci-runner-infra.md` is cited at `:31,181,918`. Evidence: inspected (code at HEAD; `grep "driver detail" src/` empty).
- [x] Correct the engine integration design sample and its "two added `println!`s" sentence (`docs/research/alternate-driver-support/03-engine-integration-design.md`) to planned output with the single detail print and no `:106` anchor. Evidence: inspected.

## Correction record (D2)

- [x] Add `docs/review-2026/corrections-2026-12-25.md` recording D1–D6 with evidence and dispositions, and stating window #6's true contents against the immutable tagged README block. Evidence: inspected (commit list of window #6 read from first-parent history).

## Release-gate boundary (D4, alpha-rel-03)

- [x] Make `recovered()` in `scripts/check-release.py` select closed windows with `count > limit`, not `>=`. Evidence: inspected (code change), measured by the next row.
- [x] Add the boundary test `test_closed_window_at_limit_is_not_recovered` to `tests/test_release.py` (a two-change window tagged under `max_changes: 2` passes with no notice). Evidence: measured (`python3 -B tests/test_release.py` -> 34 tests OK, 2026-12-25).
- [x] Confirm the positive case still fires (`test_closed_window_over_limit_is_recorded_not_passed`) and the live gate no longer warns for `v0.1.0-alpha.3`, `v0.1.0-alpha.5` or `v0.1.0-alpha.6` at the limit; only the genuinely over-limit `v0.1.0-alpha.1` (count=9) and `v0.1.0-alpha.4` (count=6) still warn. Evidence: measured (the same suite; the live gate at HEAD prints exactly those two warnings).

## Budget acceptance (D5, chat-api-02)

- [x] Add the acceptance-scenario requests to `loopback_chat_has_structured_stops_usage_and_errors`: `max_tokens` alone and an equal `max_completion_tokens`/`max_tokens` pair both answer 200 with the budget-1 usage; the fixture call counts become 5 and 8. Evidence: inspected (code change); measured 2026-12-27 -- the test passes under `cargo test --locked --features local-chat-api --test local_chat_api` (10 passed, 0 failed, 2 ignored).

## Registration and rebuild

- [x] Register `review-wave2-corrections` in the `openspec/SPRINTS.md` active-changes table. Evidence: inspected.
- [x] Add one `new-this-wave` row for this package and record the authored-at commit for `orev-ruling-bindings` in `openspec/SHA-PROVENANCE.md`. Evidence: inspected.
- [x] Regenerate `openspec/INDEX.md` and rebuild the proof ledger. Evidence: inspected (Python, not a Rust build).

## Validation

- [x] `python3 -B tests/test_release.py` passes with the boundary test. Evidence needed: measured.
- [x] `cargo test --locked --features cuda` for the strengthened Rust test. Measured 2026-12-27 at base `9d4428710bf331ca5786827c2b0e24ece7e019a0` (rustc/cargo 1.100.1): that command runs 93 tests with 0 failed and 2 ignored, but `tests/local_chat_api.rs` is `#![cfg(feature = "local-chat-api")]`, so that feature set compiles none of its tests -- the command does not exercise the strengthened test. The test was measured with the feature that owns it: `cargo test --locked --features local-chat-api --test local_chat_api` -> 10 passed, 0 failed, 2 ignored, including `loopback_chat_has_structured_stops_usage_and_errors ... ok`. The audit owns the tick.
- [x] `cargo clippy --locked --features cuda` clean. Measured 2026-12-27 at base `9d4428710bf331ca5786827c2b0e24ece7e019a0`: finished with no warning and no error. The audit owns the tick.

## Notes

No release, tag, device, driver, model or download action. The only gate run
is the Python release suite and the ceremony gates. Window #7 carries this
package as its fourth tracked change.

- 2026-12-25 — post-commit audit of `4623e5a` (single ticks writer): ticked the GAP-DOC-01 status row (`grep "driver detail" src/` empty; `src/main.rs:106` is the FP32 matvec metric; `04-ci-runner-infra.md:31,181,918` cited, all three carrying the literal `atol=0.00001, rtol=0.00001`), the integration-design row (single planned detail print, no `:106` anchor), the D2 record row (`git log --first-parent v0.1.0-alpha.5..v0.1.0-alpha.6` = six commits against the immutable tagged README block), the `count > limit` row (`scripts/check-release.py:275`), the boundary-test row and the Python-suite row (both measured here: `python3 -B tests/test_release.py` = 34 tests OK, boundary and positive tests bound to `alpha-rel-03`), the positive/live-gate row (live gate PASS count=4 limit=5; warnings only `alpha.1` count=9 and `alpha.4` count=6, none at the limit; the pre-fix `>=` false notices cannot be re-derived from HEAD), the D5 request row on inspected code only (`max_tokens` alone and the equal pair both asserted 200; fixture counts 5 and 8; the test stays `NOT_RUN`), and the three registration/rebuild rows (SPRINTS entry; SHA-PROVENANCE `new-this-wave` base `afeffd2f0b81c77c24d93b2de7105b54081b4149` and `orev-ruling-bindings` authored-at `d76f2f77479113993140cb4c93981375aeb9893f`; INDEX and ledger rebuild). Left unchecked only the two cargo rows (`cargo test`, `cargo clippy`) as `NOT_RUN` under the paused builds. Gates at HEAD: gen-checksums VERIFY OK 77/77; proof gate --build 29/62 proven with only the generated timestamp differing from HEAD, --check exit 1 with the expected 34 hard failures (33 unproven plus the gap-manifest acceptance); spec-index OK; version truth 0.1.0 == v0.1.0; regression 0 over limit / 0 scope gaps / one false-positive PREVENT unwrap warning in integration-test code; check-release PASS count=4 limit=5; D-REV-1 sweep zero private-path/host/BDF hits. Recorded remainders: the pre-fix `>=` notice also fired for `v0.1.0-alpha.3` at the limit (unmentioned in D4), the D2 list omits `9b8ca24`, and the traceability one-label sentence was corrected to match this file's delegated measured claim; no other prose rewritten.

2026-12-27 post-commit audit at `85ad410`: ticked both validation rows on a
re-run. `python3 -B tests/test_release.py` -> 34 tests OK (boundary and positive
cases). The strengthened Rust test runs under the feature that owns it:
`cargo test --locked --features local-chat-api --test local_chat_api` -> 10
passed, 0 failed, 2 ignored, with
`loopback_chat_has_structured_stops_usage_and_errors ... ok` (the `--features
cuda` command compiles none of that file). `cargo clippy --locked --all-targets
--features cuda -- -D warnings` clean.
