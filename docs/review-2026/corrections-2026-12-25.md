# Review corrections — 2026-12-25

An independent Opus review of the `d76f2f7` wave returned six defects (D1–D6).
Each is stated here with the evidence that confirmed it and where its
correction landed. Corrections that touch release behaviour are implemented in
`openspec/changes/review-wave2-corrections/`; the two driver-doc corrections
are documentation edits in the same wave. No release tag or README release
block is rewritten.

## D1 — Planned prints were described as landed, with a wrong anchor

`docs/review-2026/gaps.md` GAP-DOC-01 status and
`docs/research/alternate-driver-support/03-engine-integration-design.md:694`
said two added `println!`s in `check_cuda` sit at `src/main.rs:92` and `:106`.
Code truth: `:92` is the existing `CUDA {description}` line; `:106` is the
pre-existing FP32 matvec metric print; the driver-detail line the design
samples (`driver detail: NVRM version: …`, `03-engine-integration-design.md:689`)
does not exist in `src/` (`grep "driver detail" src/` is empty). The prints are
planned, not landed.

Corrected: both docs (dated 2026-12-25, D1).

## D2 — The alpha.6 README note misdescribes release window #6

`README.md:64` (immutable after tag `v0.1.0-alpha.6`) describes window #6 as
"two documentation gaps and one audit pass, no code change". The window also
carried GAP-DOC-02 and two code commits (`a5b8f38` the self-defeating
single-export test fix, `fd1fca9` the interposer-test move with the GAP-DOC-02
re-derivation), plus `9b8ca24` (the window #5 release-gate record), `cce13f5`,
`cb3fcae` and the free README note commit — six first-parent commits.

A tagged README release block is not rewritten. This record is the dated
correction; the `v0.1.0-alpha.7` note describes window #6 correctly.

## D3 — The CI-runner doc citation missed the line

GAP-DOC-01's Location cited `04-ci-runner-infra.md:31,178,918`; the atol
literal is at `:181`. Corrected in `docs/review-2026/gaps.md`.

## D4 — The recovered-overrun notice fired at exactly the limit

`scripts/check-release.py` `recovered()` selected closed windows with
`count >= limit`, so a compliant window that used its whole budget was reported
as having "recovered an overrun" — observed for `v0.1.0-alpha.3`,
`v0.1.0-alpha.5` and `v0.1.0-alpha.6`, each at `count=5 limit=5` (the audit of
`4623e5a` found the third, alpha.3, that this record first missed). The `alpha-rel-03` requirement and
its "closed window over the limit is recorded, not passed" scenario say *more*
counted changes than the limit. Fixed to `count > limit` with a boundary test
(`TestCountingAndLimits.test_closed_window_at_limit_is_not_recovered`), run as
`python3 -B tests/test_release.py` (34 tests OK).

## D5 — The chat-api-02 acceptance scenario was untested

The bound test asserted only the conflicting-pair rejection. The requirement's
second scenario — one valid budget, or both spellings with the same value, is
accepted — had no assertion. Added to
`tests/local_chat_api.rs::loopback_chat_has_structured_stops_usage_and_errors`
(`max_tokens` alone and an equal `max_completion_tokens`/`max_tokens` pair, both
200 with the budget's usage); the fixture call counts move 3→5 and 6→8. The
Rust test stays `NOT_RUN` until the paused builds resume.

## D6 — Requirement-id marker indentation

Already corrected before this record landed (`d76f2f7`).

## Release v0.1.0-alpha.7 and its note (post-release audit)

The note is tagged and is not rewritten; this record carries its four
audit faults.

- The note does not say that window #7 is itself over the limit. The note
  commit counts as a tracked change here — it demotes the old
  `## Latest alpha: v0.1.0-alpha.6` heading, so the note block is no longer
  stripped and the commit is not excluded as every earlier note commit was —
  and window #7 closes with six counted changes against `max_changes: 5`. The
  gate therefore prints `WARNING: release v0.1.0-alpha.7 recovered an
  overrun: window count=6 reached limit=5` beside the PASS. A purely
  appending note stays free; renaming the previous heading does not.
- "Close release windows #6 and #7" overstates: window #6 was already closed
  by the `v0.1.0-alpha.6` tag; alpha.7 records its dated correction.
- Only the alpha.3 phantom notice is recorded verbatim in `ops/ci/GATES.md`;
  the alpha.5 and alpha.6 phantom notices are confirmed by the window counts
  and by replaying the pre-fix `>=` comparison at those tags, not by a
  recorded transcript.
- The window-#6 sentence is not exhaustive: `9b8ca24` and `cce13f5` are two
  further counted window-#6 changes this record itself lists.

## Known remainders from the same review

- `03-engine-integration-design.md:185` cites `src/main.rs:92` for the
  description's one consumer; the path is right, the line number was not
  re-checked in this wave.
- Requirement-id coverage is 64 of 198 requirement headings tree-wide; the rest
  are tracked by the owner queue, not silently inherited here.
