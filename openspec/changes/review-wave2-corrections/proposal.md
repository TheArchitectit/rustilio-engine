# Proposal: apply the six findings of the post-d76f2f7 review

## Why

An independent Opus review of the `d76f2f7` wave returned six defects with
file:line evidence. D6 was corrected in `d76f2f7` itself. The rest stand at
HEAD and each is a statement or a gate behaviour contradicted by the code:

- D1: `docs/review-2026/gaps.md` GAP-DOC-01 and the engine integration design
  describe two diagnostic `println!`s as landed at `src/main.rs:92` and `:106`;
  `:106` is the pre-existing FP32 matvec metric print and the planned
  driver-detail print does not exist in `src/`.
- D2: the `v0.1.0-alpha.6` README note misdescribes release window #6 as "no
  code change"; the window carried GAP-DOC-02 and two code commits.
- D3: GAP-DOC-01's Location cites `04-ci-runner-infra.md:178`; the literal is
  at `:181`.
- D4: `scripts/check-release.py` `recovered()` selects closed windows with
  `count >= limit`, so a compliant window that uses its whole budget is
  reported as "recovered an overrun" — observed live for `v0.1.0-alpha.3`,
  `v0.1.0-alpha.5` and `v0.1.0-alpha.6`, each at `count=5 limit=5`. The `alpha-rel-03` requirement says
  *more* counted changes than the limit.
- D5: the `chat-api-02` bound test asserts only the conflicting-pair rejection;
  the "one budget or two equal budgets are accepted" scenario has no
  assertion.

## What changes

- Two driver-doc corrections and one citation correction (D1, D3).
- One dated correction record, `docs/review-2026/corrections-2026-12-25.md`
  (D2), because a tagged README release block is not rewritten; the
  `v0.1.0-alpha.7` note carries the correct window #6 description.
- `recovered()` compares strictly (`count > limit`) and a boundary test binds
  the at-limit case (D4), run as `python3 -B tests/test_release.py`.
- The bound Rust test gains the acceptance-scenario requests (D5); it stays
  `NOT_RUN` until the paused builds resume.

## What does not change

- No requirement text. The boundary rule is already the `alpha-rel-03` text
  ("more counted changes than the limit") and the budget rule is already
  `chat-api-02`; the ids keep their single home in `orev-ruling-bindings`,
  so this package carries no spec delta.
- No release, tag, device, driver, model, download or Rust build.

## Decision references

- **alpha-rel-03 — the cadence limit fails closed at the threshold.** D4 makes
  the implementation match the requirement's "more counted changes than the
  limit" wording; the boundary test joins the existing source marker set.
- **chat-api-02 — token budget precedence is rejection, not override.** D5
  adds the acceptance-scenario assertions to the already bound test.
- **D-REV-2 fail-closed doubles.** The new release test uses synthetic git
  fixtures only, as do its neighbours.
- **D-REV-5 SHA provenance.** One `new-this-wave` row, base only.

## Capabilities

None. This package changes no requirement and adds no delta; it corrects
implementation and tests against existing requirements and corrects prose.

## Impact

`docs/review-2026/gaps.md`, `docs/research/alternate-driver-support/03-engine-integration-design.md`,
one new `docs/review-2026/corrections-2026-12-25.md`, `scripts/check-release.py`,
`tests/test_release.py`, `tests/local_chat_api.rs`, `openspec/SPRINTS.md`,
`openspec/SHA-PROVENANCE.md`, `openspec/INDEX.md` and the proof ledger.
