# Execution plan — alpha release discipline

This queue defines `scripts/check-release.py`, `scripts/release-policy.json`, `tests/test_prevention.py`, `docs/RELEASING.md` and the `scripts/check-local.sh` wiring. The gate, its policy file and the prevention tests are committed at HEAD; the boxes stay unchecked because each needs its named evidence at a recorded reviewed head, not because the artifacts are absent. A task is complete only with the named evidence at a committed HEAD; a plan, a code read or a local experiment is not a result. Nothing here creates a tag, cuts a release, dispatches a workflow, runs cargo, or touches a device or the network.

## A — Committed-HEAD gate, policy and history safety

- [ ] 1.1 Add `scripts/check-release.py` using only the Python 3.11+ standard library and the local Git executable; make default mode read the committed HEAD tree. Evidence: script path and `python3 -B scripts/check-release.py --help`.
- [ ] 1.2 Track `scripts/release-policy.json` with `max_changes` as a positive integer with no default; block on a missing, malformed, zero or negative value. Evidence: policy file and a malformed-value block.
- [ ] 1.3 Reject a dirty tracked working tree or index before counting, naming the dirty paths; reject shallow history and a missing base object. Evidence: one dirty-tree case, one shallow case and one missing-base case, each blocked with its reason.
- [ ] 1.4 Print a human-readable summary; use exit 0 for PASS and nonzero when blocked. Do not promise JSON or any other exit-code meaning. Evidence: captured output for one pass and one block.

## B — Cadence counting and the two exclusions

- [ ] 2.1 Walk the first-parent line from HEAD to the fixed base, treating the base as zero releases and each merge as one step without walking its second-parent line. Evidence: fixture history with a merge counts once.
- [ ] 2.2 Count a step only when its diff against the first parent contains a non-excluded path; count the whole commit when any non-excluded path is present. Evidence: fixture commits for empty, excluded-only, mixed and ordinary diffs.
- [ ] 2.3 Exclude an automated log-only commit only when every changed path lies under `docs/qa/automated-runs/`. Evidence: fixture pair where one excluded commit counts zero and one mixed commit counts one.
- [ ] 2.4 Exclude a README-only commit only when its diff outside the dedicated `## Latest alpha: ...` section is byte-identical to the first parent; parse the section up to the next level 2 heading. Evidence: fixture pair for a section-only edit and an unrelated README edit.
- [ ] 2.5 Require every release window, including the first, to contain at least one counted change, and a candidate to have a substantive change since the last release. Evidence: a zero-change first window, a zero-change later window and a zero-change candidate each block.

## C — Limit, early release and overdue recovery

- [ ] 3.1 Read the limit from the tracked policy file and keep the CLI to `--candidate` only; no argument overrides `max_changes`. Evidence: policy values of 1, 5 and an invalid value behave as defined; an added override switch is rejected by review.
- [ ] 3.2 Block an open window at or above the limit when no validated tag closes it; name the count, limit and missing release. Evidence: fixture history at the threshold is blocked.
- [ ] 3.3 Check every window, not only the first: a window already closed by a validated tag that reaches or exceeds the limit is recorded as a labelled overdue-recovery notice, and a release below the limit passes once at least one validated release exists. Evidence: a closed window at the threshold records the notice; a release below it passes.
- [ ] 3.4 Refuse an over-limit batch in every mode, including candidate mode, with no rebase, reset, amend or rewrite; an over-limit batch must be refused, not warned. Evidence: a default-mode open window and a candidate at or above the limit are both refused while every commit object is unchanged. Current state: the committed gate refuses a default-mode open window and, since the LI-04 fix (`d751ba8`), refuses a candidate at or above the limit as well (`scripts/check-release.py:319,342-343`; measured `python3 -B tests/test_release.py` 33 tests OK) — refused, not warned, with no rebase, reset, amend or rewrite.

## D — Contiguous first-parent alpha tags and the HEAD block

- [ ] 4.1 Discover only local tags matching `v0.1.0-alpha.N`; require N to start at 1 and increase by one with no gap, duplicate or out-of-order number. Evidence: tag-set fixtures for valid, gapped, duplicated and reordered sets.
- [ ] 4.2 Require each tag's commit to sit on the first-parent line after the base and to be reachable from HEAD; validate every tag after the base, not only the latest. Evidence: an off-line, pre-base or mid-sequence invalid tag blocks with its name.
- [ ] 4.3 Require `Cargo.toml` at HEAD to remain `0.1.0` and change no P6 task or gate state; state that tags are local and the gate cannot prove a remote tag set. Evidence: diff showing no crate-version or P6 change plus the guide wording.
- [ ] 4.4 Require the HEAD README block to equal the latest tagged section, or to be absent before the first tag, except in candidate preview. Evidence: mismatched, stale and pre-first-tag fixtures.

## E — README release-note validation

- [ ] 5.1 On each tagged commit, require exactly one level 2 heading `## Latest alpha: v0.1.0-alpha.N` matching the tag number. Evidence: fixture with zero, one and two headings.
- [ ] 5.2 Require the two plain lines `Changed: ...` then `Verify: ...`, separated by a blank line so Markdown renders them separately, with no other field shape. Evidence: fixture with valid lines, with missing or reordered lines, and with decorated fields.
- [ ] 5.3 Require the section to change against the first parent and to differ from the previous release's section. Evidence: fixtures for unchanged, version-only and recycled summaries.
- [ ] 5.4 Reject placeholders and cosmetic edits and print that human review is still required. Evidence: placeholder fixture blocks; a valid fixture prints the human-review notice.
- [ ] 5.5 At every release cut, remove older visible `## v0.1.0-alpha.N` sections before candidate validation; reject them with heading and line details at committed HEAD in default and candidate modes, ignore fenced/commented examples, and leave historical tags unchanged. Evidence: `tests/test_release.py` latest-only default/candidate, clean-layout, hidden-example and immutable-history fixtures at a reviewed committed HEAD.

## F — Candidate preview

- [ ] 6.1 Add `--candidate v0.1.0-alpha.N` running the same count, limit, numbering and README checks against committed HEAD, including a prospective next section and a refusal at or above the limit. Evidence: valid candidate fixture prints ready; a candidate at or above the limit is refused. Current state: the over-limit candidate refusal is implemented (LI-04, `d751ba8`) and fixture-measured (threshold, below-limit and over-limit candidate cases green in `tests/test_release.py`, 33 tests OK); what remains unmet here is this package's own review tick, not the refusal.
- [ ] 6.2 Assert no writes in candidate mode: no file, tag, ref, index or reset change; capture `git for-each-ref`, `git status --porcelain` and file hashes before and after. Evidence: identical captures and no new ref.
- [ ] 6.3 State in the candidate report that tagging needs separate authorization; block an out-of-sequence, already-tagged, over-limit or invalid-README candidate without writing. Evidence: one negative fixture per refusal.

## G — Maintainer-written failure registry and prevention test

- [ ] 7.1 Define the committed append-only row shape in `.guardrails/failure-registry.jsonl` using the AIGGP shape — a unique `FAIL-<id>` `failure_id`, `timestamp`, `category`, `severity`, `error_message`, `root_cause`, `affected_files`, `fix_commit`, `regression_pattern`, `prevention_rule`, `status`, `evidence` and `spec_path` — plus a `regression_test` naming a local `Class.method`. The gate never writes a row; a maintainer appends in the reviewed fix. Evidence: fixture registry whose original bytes are unchanged after a reviewed append and after a gate run.
- [ ] 7.2 Add `tests/test_prevention.py` that loads every named local test, runs it, and blocks on a missing name, a skipped result or zero discovered tests. Evidence: passing registry plus one missing-name and one skipped-name case.
- [ ] 7.3 Make the gate invoke `python3 -B tests/test_prevention.py` and block the release when prevention fails. Evidence: gate output on a failing prevention run.
- [ ] 7.4 Reject duplicate `failure_id` values, require a distinct ID linked to the earlier one on recurrence, and protect registry history from truncation or reordering. Evidence: duplicate-id fixture blocks; history hash unchanged.

## H — First observed failure prevention

- [ ] 8.1 Commit the first real observation as one registry row: an unsafe alternate-driver workflow draft was moved outside active workflows at `461c9ca`. Evidence: the row and its `evidence` field naming the commit and moved path.
- [ ] 8.2 Add the static regression that blocks when any workflow file whose filename or text carries the disabled lane's markers (`nvdriver`, `nvidia_rs` or a GPU-lane label), whatever its trigger, returns under `.github/workflows/`, whatever its filename; state that filename matching alone is not the check. Evidence: pass at HEAD and a renamed fixture that restores the lane markers blocks.
- [ ] 8.3 State in the row and traceability that the underlying safety defects remain open and unfixed, and that the check is scoped to this lane rather than universal. Evidence: prevention text and an open-defect note.

## I — Local wiring and scope verification

- [ ] 9.1 Call the release gate first in `scripts/check-local.sh` after changing to the repository root; forward only an optional `--candidate VERSION`; reject any other argument and leave the cargo checks unchanged. Evidence: shell script diff and a usage case.
- [ ] 9.2 Add `docs/RELEASING.md` with the release record example, the commit-then-validate order, separate tagging authorization and the postcheck. Evidence: guide path and its reviewed content.
- [ ] 9.3 Confirm the package creates no tag, release, dispatch, cargo run, device access or network access, contains no private project name, hostname, username or absolute path, and claims no external enforcement. Evidence: unchanged tag list, command log limited to reads and local checks, and a claim statement.
