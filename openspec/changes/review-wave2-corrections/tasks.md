# Tasks

No box is checked. The post-commit independent audit owns every tick. Heavy
Rust builds are paused on this host (page-cache investigation), so the
strengthened Rust test is `NOT_RUN` and no row may lean on it.

## Driver-doc corrections (D1, D3)

- [ ] Correct the GAP-DOC-01 status in `docs/review-2026/gaps.md`: the planned driver-detail print is not landed, `src/main.rs:106` is the pre-existing matvec metric, and `04-ci-runner-infra.md` is cited at `:31,181,918`. Evidence: inspected (code at HEAD; `grep "driver detail" src/` empty).
- [ ] Correct the engine integration design sample and its "two added `println!`s" sentence (`docs/research/alternate-driver-support/03-engine-integration-design.md`) to planned output with the single detail print and no `:106` anchor. Evidence: inspected.

## Correction record (D2)

- [ ] Add `docs/review-2026/corrections-2026-12-25.md` recording D1–D6 with evidence and dispositions, and stating window #6's true contents against the immutable tagged README block. Evidence: inspected (commit list of window #6 read from first-parent history).

## Release-gate boundary (D4, alpha-rel-03)

- [ ] Make `recovered()` in `scripts/check-release.py` select closed windows with `count > limit`, not `>=`. Evidence: inspected (code change), measured by the next row.
- [ ] Add the boundary test `test_closed_window_at_limit_is_not_recovered` to `tests/test_release.py` (a two-change window tagged under `max_changes: 2` passes with no notice). Evidence: measured (`python3 -B tests/test_release.py` -> 34 tests OK, 2026-12-25).
- [ ] Confirm the positive case still fires (`test_closed_window_over_limit_is_recorded_not_passed`) and the live gate no longer warns for `v0.1.0-alpha.5` and `v0.1.0-alpha.6`. Evidence: measured (the same suite; the live gate run before the fix showed both warnings, after it shows none).

## Budget acceptance (D5, chat-api-02)

- [ ] Add the acceptance-scenario requests to `loopback_chat_has_structured_stops_usage_and_errors`: `max_tokens` alone and an equal `max_completion_tokens`/`max_tokens` pair both answer 200 with the budget-1 usage; the fixture call counts become 5 and 8. Evidence: inspected (code change); the test is `NOT_RUN` until compiled.

## Registration and rebuild

- [ ] Register `review-wave2-corrections` in the `openspec/SPRINTS.md` active-changes table. Evidence: inspected.
- [ ] Add one `new-this-wave` row for this package and record the authored-at commit for `orev-ruling-bindings` in `openspec/SHA-PROVENANCE.md`. Evidence: inspected.
- [ ] Regenerate `openspec/INDEX.md` and rebuild the proof ledger. Evidence: inspected (Python, not a Rust build).

## Validation

- [ ] `python3 -B tests/test_release.py` passes with the boundary test. Evidence needed: measured.
- [ ] `cargo test --locked --features cuda` for the strengthened Rust test. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).
- [ ] `cargo clippy --locked --features cuda` clean. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).

## Notes

No release, tag, device, driver, model or download action. The only gate run
is the Python release suite and the ceremony gates. Window #7 carries this
package as its fourth tracked change.
