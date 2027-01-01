# Review — tested before done (test-evidence-discipline)

- **Branch:** `work/2026-12-31-tested-before-done`
- **Verdict: FAIL** at `380064577e75a9ab0e0bcba380d04423db3926f0`
  (base `a9763a64c90152da9cdc9ff13cb824048a2ba531`)
- Commits: `1c0bdfb` requirement + spec + gate + tests + docs + findings,
  `2671add` lifecycle fixture notes, `3800645` GPU leg.
- Reviewer: independent; did not write this code; the worktree was read only. The
  only file written by this review is this note, and it is left uncommitted. No
  tag, ledger, registry or task box was touched.
- Environment: `CARGO_TARGET_DIR=/var/tmp/tbd-review-target`,
  `TMPDIR=/var/tmp/tbd-review-tmp`, `CARGO_HOME=/var/tmp/tested-before-done-cargo`,
  `RUSTUP_HOME=/var/tmp/tested-before-done-rustup`, both target and temp removed
  after the run. No GPU, no device, no model, no network gate action was taken.

The paper is strong and nearly every machine check is green. The verdict is FAIL
on one point only: **the enforcement can still accept a GPU-untested record, on
the ordinary path, and the repository's own fixtures write exactly that shape.**
The named path is in F1 below.

## F1 — BLOCKING — a GPU-untested acceptance passes: the GPU leg accepts an ordinary CPU test file, and a runner entry is bound to no commit

Reproduced at this commit, no worktree write:

```sh
cd /var/tmp/tbd-probe && python3 -B probe3.py
# commit 16abf89d6715 tree: ['review.md', 'tests/test_slice_ledger.py']
# check leg -> ACCEPTED
# GPU leg -> ACCEPTED
```

The record was

```text
Tests executed:
- tests/test_slice_ledger.py

GPU tests executed:
- tests/test_slice_ledger.py
```

on a commit whose only test target is a one-function CPU stub. Both gate legs
return `None` (`scripts/slice_partitions.py:115` `evidence_error`), so `accept`
proceeds to `store.transact` and writes the acceptance event. No GPU test, no GPU
runner and no GPU result exists anywhere in that tree.

Two independent causes, both in `evidence_error`'s GPU branch:

1. `GPU_ENTRY` (`scripts/slice_partitions.py:80-81`) admits any `path` ending
   `.py`, `.rs` or `.sh`, and `GPU_RUNNERS` (`:82`) then skips the commit check
   for all of them. Any test file at the commit satisfies the mandatory second
   leg. Requirement 04's own text is narrower than the code: "its
   `GPU tests executed:` entry names the standing GPU battery result or runner at
   that commit". A CPU test file is neither, and the gate cannot tell the
   difference because it never looks for a GPU marker.
2. The commit binding is applied only to the recorded-result branch
   (`.md`/`.json`/`.txt`) at `:149-151`. A runner entry gets no commit check at
   all, so scenario "a GPU result for another commit is refused" is proven for
   results only; a runner named in a record whose battery last ran at an older
   SHA resolves.

This is not theoretical: the fixtures that this change had to touch to keep the
suites green use precisely this shape. `tests/test_slice_ledger.py:98` writes
`scripts/run-gpu-tests.sh::gpu_parity` over a script whose body is
`cargo test --features cuda gpu_` (plausible), but
`tests/test_collaborative_slices_protocol.py:80` and
`tests/test_collaboration_workflow.py:53` both write
`tests/fixture_gpu.py::gpu_fixture` over a two-line CPU stub
(`def gpu_fixture(): pass`). The accepted precedent in the tree is therefore "a
`.py` with a `gpu_` name is the GPU leg", and that record is accepted at any SHA.

Per the mandate this is the immediate FAIL: the requirement text says nothing
GPU-untested may be accepted, and an acceptance whose GPU leg names a CPU stub is
GPU-untested while the gate reports success. Minimal fix (either is enough, both
is better):

- require a GPU marker on a runner entry — the path or the selector carries the
  GPU token (`gpu`, `cuda`, `nv`) — or drop the runner branch and accept only the
  recorded-result form that carries the accepted commit;
- add the negative test this hole leaves unproven, e.g.
  `test_accept_refuses_a_cpu_test_file_as_the_gpu_leg`, asserting the exact
  record above is refused. Under the rule this change imposes on everyone else,
  an untested leg is an unclaimable gap, and no such test or finding row exists.

## F2 — MEDIUM — the documented section terminator is not the implemented one

The design (`design.md:18-22`), the interfaces list (`:45-47`) and
`CONTRIBUTING.md` all say the section "ends at the next heading", and the design
explicitly allows a plain-text heading ("Markdown headings are allowed"). The
loop at `scripts/slice_partitions.py:91-114` breaks only on a blank line or a
line starting `#`. With both headings adjacent and no blank line:

```text
Tests executed:
- tests/test_slice_ledger.py
GPU tests executed:
- scripts/run-gpu-tests.sh::gpu_parity
```

the check leg reads the literal token `GPU` as an entry and refuses with
`names 'GPU', which is not a test file or path::selector target`
(`probe2.py`, case `cpu_test_file_as_gpu_leg`). Dangerous direction is the safe
one — it refuses — but the contract a contributor is told to follow is not the
contract enforced, the message names the wrong cause, and no test pins the shape:
`EvidenceBoundary.test_entries_are_read_from_the_named_section` uses only the
blank-line form. Terminate on either heading spelling, and test the adjacent
shape.

## F3 — MEDIUM — the package's own GPU leg is unexecuted and is tracked without resolution criteria

Commit `3800645` honestly writes `GPU tests executed: NOT_RUN at this commit`.
Requirement 02 then requires the gap to be an open finding with a named owner and
resolution criteria. It is only a sentence in `traceability.md`'s "Open gap"
column ("recorded as NOT_RUN with the lead as owner"). There is no F4 row in
`findings.md` with criteria, so the one gap this package creates for itself does
not meet the form it imposes. Add the row. (Citing the lead as owner is fine;
owner rows for the change's own leg are exactly what requirement 02 is for.)

## F4 — LOW — the grandfathering date is honest and documented, but not the instant the rule landed

`EVIDENCE_RULE_FROM = "2027-01-01T00:00:00Z"` (`:73`) sits after the landing day
(2026-12-31). Timing is right for comparison — ledger stamps are
`%Y-%m-%dT%H:%M:%SZ` (`scripts/slice_ledger.py:32`), so the string compare at
`:169` is total and correct. Two rulings:

- The **write path is bound unconditionally**: the accept loop at `:299-302` does
  not consult the boundary, so from landing no leg-less acceptance can be
  created. That is the property that matters, and it holds.
- The **report path** therefore skips leg-less acceptances made in the window,
  which is narrower than requirement 05's "binds the records made after this rule
  lands". It is disclosed: `design.md:67-68` calls it "a short grandfathering
  window" and the code comment says the same. Honest, and I do not treat it as
  concealment — but `CONTRIBUTING.md`'s "binds from the instant it landed" is the
  true statement about `accept` and a slightly off one about `check`. Set the
  constant to the landing instant at handoff and the mismatch disappears.

## F5 — LOW — the grandfather is keyed on the last event, not the acceptance event

`:169` compares `state["last"]`, maintained by every event
(`scripts/slice_session_state.py:67`). A partition accepted before the rule that
receives one post-boundary event is re-examined and reported, i.e. an earlier
acceptance can be reddened after the fact — the one thing requirement 05's third
scenario forbids. The `EvidenceBoundary` test supplies a synthetic `last` and
cannot see this. Use the acceptance event's own stamp.

## F6 — LOW — read-back counts in commit messages

`3800645` says the ledger suite holds "22 test methods". `grep -c 'def test_'`
returns 22, but one of those is the fixture source string at
`tests/test_slice_ledger.py:96`; unittest runs **21**, which matches the report.
`1c0bdfb`'s "19" is the same off-by-one (18 real at that commit). The accept-path
line numbers are a line or two out (`300` is the `evidence_error` call, the
`raise` is `302`) but every other quoted line number is exact. Cosmetic only.

## Ruling on point 1 — the requirement is right in substance

Five requirements, paragraphs 349 / 379 / 295 / 325 / 361 characters, all under
the strict limit; `openspec validate --all --strict` gives
`Totals: 65 passed, 0 failed (65 items)`, one item more than the 64-item base.

(a) No accept without both legs at the SHA: stated in 01 and 04, and the accept
path implements both. **Except through F1**, which is why my verdict is FAIL.

(b) Tooling-only changes satisfy the GPU leg with the standing battery at the
SHA: correct and explicit — requirement 04 paragraph 3 and the scenario at 69-71.
The recorded-result branch that implements it checks the commit, and a record for
another SHA is refused (`md_with_other_commit` in `probe2.py`).

(c) It authorises supervised GPU tests only: correct, and stated three times
(`spec.md:54`, `CLAUDE.md` bullet, `CONTRIBUTING.md`) including the explicit
exclusion of driver install, module load, reset, reboot, power cycle and
qualification. Nothing in the diff touches nvdriver, a device or a module.

(d) "GPU behavior pending" impossible to accept: correct in wording, and
enforced only as far as F1 permits. With a CPU stub in the GPU section the gate
accepts, so the state the scenario forbids is reachable.

## Ruling on point 2 — enforcement is the right shape; one hole, one bypass-free

- Fail-closed: yes, in the primary sense. `accept` refuses before
  `store.transact` (`:299-302`), one leg alone refuses with a message naming the
  missing section (`test_accept_without_named_tests_is_refused`,
  `test_accept_without_gpu_tests_is_refused` both assert the partition stayed
  `in_review`, i.e. no event written), and a name absent from the tree refuses
  the exact target and the abbreviated SHA. `check`'s audit failure path exits 1
  with `test-evidence audit not run` (`:184-189`) rather than passing silently.
- Not a weakening of the pre-existing gates: the note/evidence existence loop and
  `session_rules.completion_error` are untouched and still run after the new
  check. `replay_check` is called, not replaced (`check` wraps it and returns its
  result when there are no findings).
- No bypass: `--skip-evidence` exits 2 from argparse, the flag does not exist, no
  environment variable consults a skip, and the only accept entry points are
  `scripts/slice_partitions.py accept` and `scripts/collaboration.py accept`,
  which delegates to it. `scripts/slice_ledger.py accept` is a retired slice-level
  command that raises `Refused(2)` (`scripts/slice_ledger.py:508-510`), so it writes no event. One hole
  (F1) and no bypass (the switch would be a bypass; F1 is an accepted shape).
- Forward-only: implemented, documented and tested
  (`EvidenceBoundary.test_an_earlier_acceptance_is_grandfathered`,
  `test_an_acceptance_from_the_rule_onward_is_reported`, which asserts two
  findings and the `test-evidence-discipline-05` tag on the GPU one). The live
  registry still replays clean:
  `gate-report: claim-ledger OK — 47 parents; 48 partitions; 0 finding(s); tip 93394553b97f`.
  Boundary and window are honest; see F4 and F5 for the two precision defects.
- Mutation controls exist and are real, not proxies: `mutated()` copies the whole
  `scripts/` tree into the fixture and imports `self.ENFORCEMENT` verbatim
  (asserted present, then asserted absent after replacement).
  `test_removing_the_enforcement_reddens_the_negative_tests` removes the loop and
  asserts the bare record then accepts; `test_dropping_the_gpu_leg_reddens_its_negative_test`
  narrows `(False, True)` to `(False,)` and asserts the check-only record then
  accepts. Both pass and both measure the right line.

## Ruling on point 5 — scope and hygiene are clean except F2/F3 above

- No `.devgate` in the tree or the diff; no tag moved (`v0.1.0-alpha.81` still
  `01fec39`, no tag points at this HEAD); no task box ticked (`tasks.md` is all
  `[ ]`, the independent audit keeps the ticks); no `unsafe`; `Slice: SL-0045` in
  all three commits.
- `CHECKSUMS.sha256` regenerated correctly and verifies:
  `gen-checksums: VERIFY OK — 124 checksums match`, and the
  `scripts/slice_partitions.py` digest is the new `438c1770…` to match the file.
- `CONTRIBUTING.md` (new "Tested before done" section) and the `CLAUDE.md` bullet
  say the same thing as the spec: two mandatory legs, `Tests executed:` and
  `GPU tests executed:`, resolution in the accepted tree, unaccepted rather than
  pending, unexecuted behaviour as an owned finding, GPU test execution only and
  no driver/module/reset/reboot/qualification. `docs/HANDOFF.md` points a blocking
  note at the owning change. One wording nicety only: see F4 on "from the instant
  it landed".
- Fixture changes are naming-only, as claimed: `tests/test_collaborative_slices_protocol.py`
  adds two headings and two stub files, `tests/test_collaboration_workflow.py`
  the same; neither touches a claim, submit or accept call, and both suites pass
  (26 and 3 tests, OK).
- Unregistered requirement ids: honest and consistent with precedent, and it is
  what keeps the pinned count. `openspec/slices/requirement-tasks.jsonl` binds 82
  requirement rows across 10 of the 65 changes on disk; 55 changes including this
  one carry no binding, and no gate requires one —
  `python3 -B scripts/partition-scopes.py` (render only, no `--write`) and the
  claim-ledger check both stay clean at 48 partitions, and the traceability table
  claims no partition binding. Ruling: honest, correctly silent about a binding
  it does not claim; one sentence in `proposal.md` naming the non-registration
  would make it auditable instead of merely true.

## Ruling on point 4 — findings mechanism justified, failure registry not misused

`findings.md`'s justification is correct and matches the tree: there is no
in-tree open-findings register; `.guardrails/failure-registry.jsonl` is for fixed
defects; `collab block` blocks a claimed partition and these gaps belong to none.
The registry is untouched by the diff. F3's shape (blocking note beside the owning
change) is the right one under `CLAUDE.md` and now `docs/HANDOFF.md`.

Wording is honest on the point that has since moved: F1 says "OPEN until the lead
lands `173c307`" and F2 "OPEN until the lead lands `893366c`", both scoped
"unlanded at this head". That is a record of its writing, not a false current
claim; F2's branch has landed at `cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a` since, and the table in
`findings.md`/`traceability.md` will read stale until the lead flips it at the
landing, which the file's own closing paragraph prescribes. No objection.

## Gates run by this reviewer at `3800645`

| Gate | Line | Result |
| --- | --- | --- |
| `python3 -B tests/test_slice_ledger.py` | `Ran 21 tests … OK` | PASS |
| `python3 -B tests/test_collaborative_slices_protocol.py` | `Ran 26 tests … OK` | PASS |
| `python3 -B tests/test_collaboration_workflow.py` | `Ran 3 tests … OK` | PASS |
| `cargo test --locked` | `test result: ok. 19 passed; 0 failed` … all targets, doc-tests 0 | PASS |
| `cargo test --locked --all-features` | 63 `test result: ok` lines, `0 failed` throughout | PASS |
| `cargo clippy --locked --all-features --all-targets -- -D warnings` | `Finished dev profile` | PASS |
| `openspec validate --all --strict` | `Totals: 65 passed, 0 failed (65 items)` | PASS |
| `python3 -B .devgate/scripts/gen-checksums.py verify --repo .` | `gen-checksums: VERIFY OK — 124 checksums match` | PASS |
| `python3 -B scripts/slice_partitions.py --registry-ref HEAD check` | `gate-report: claim-ledger OK — 47 parents; 48 partitions; 0 finding(s); tip 93394553b97f` | PASS |
| `python3 -B scripts/check-release.py` | `FAIL: alpha tag v0.1.0-alpha.81 is not on the main line's ancestry after the base (neither the first-parent line nor a main-side tip brought in by a merge)` (exit 1) | base artifact, not a change defect |

The `check-release.py` line is exact output and needs its meaning stated. This
branch descends from `a9763a6`, which is before the `v0.1.0-alpha.81` cut that
landed on `main`; the tag is therefore not on this branch's ancestry and the
candidate-mode topology check refuses. It says nothing about the change: on
`main` the count reads 1 first-parent change since alpha.81, so no release is due
from this window and the release cut stays on the cadence. It is not green here
and I am not reading it as green.

## What would turn this to PASS

F1 fixed and pinned by its own negative test; F2's terminator matched to its
documented contract with the adjacent-heading shape tested; F3 recorded as a
findings row with criteria; F4's constant set to the landing instant; F5 keyed on
the acceptance event. F6 is cosmetic.


---

# Follow-up review — second pass

- **Tip reviewed:** `6a4d3dce1e75845b4024730c7d6c78a9286c972a` (commits since the
  first pass: `f301043` merge of `origin/main` `2e688aa`, then `6a4d3dc` the fix
  and the first note).
- **Verdict: FAIL still**, on two new blocking reasons below. The blocking path
  from the first pass is genuinely closed, and every other first-pass finding is
  resolved or correctly re-scoped; both new reasons are in the same class as the
  old one (the check is looser than the contract it states) plus one red gate.
- Reviewer: independent, did not write this code. Worktree read only; the only
  write is this appended section, left uncommitted. No tag, ledger or box touched.

## R1 — BLOCKING — a one-character row selector still satisfies the GPU leg

The row-name half of the new tuple is a bare substring test
(`selector not in source.stdout` in `gpu_entry_error`), so any string the runner's
script text happens to contain passes. End to end, through the real CLI:

```text
Tests executed:
- tests/test_fixture.py

GPU tests executed:
- scripts/run-gpu-tests.sh::s
```

```text
RETURN 0  STATE accepted
```

That is the ledger fixture's accept path with `tests/test_slice_ledger.py`'s
harness at this tip: exit 0 and the partition became `accepted`, with no GPU run
and no row named. `::e`, `::row` (the function definition) and `::PASS` behave the
same, all through `evidence_error` returning `None`. The design and proposal now
say the entry is "a row ... that the runner's text emits at that SHA", but the
implementation never checks for a row *name*: containment is satisfied by a
single letter. The contract is again narrower than the check, which is what the
first pass failed on. Minimal fix: anchor the selector to the runner's own row
call (the string must appear as the first argument of a `row` invocation at the
accepted SHA), require a minimum length, and pin it with
`test_accept_refuses_a_one_character_row_selector`.

## R2 — BLOCKING — the default check path is red at this tip

```sh
cargo test --locked               # tests/citation_policy.rs: no_abbreviated_sha_is_offered_as_a_pin ... FAILED
cargo test --locked --all-features # same test, same failure
```

The failure names the cause exactly:

```text
openspec/changes/product-evidence/reviews/2026-12-31-tested-before-done.md:253 names pin cd8ac69
```

`tests/citation_policy.rs` treats a `PIN_PHRASES` phrase (the landing phrase) followed
by 7-39 hex as an offered pin. This note's first-pass text, committed verbatim in
`6a4d3dc`, puts that phrase immediately before the seven-hex abbreviation of
`cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`. Reproduced a second time outside the
worktree, from a clean export of the commit (`git archive` into an empty tree, its
own target directory): the same single failure, the same line 253. A passing
`citation_policy` log found at `/var/tmp/cit.log` is not reproducible at the
commit, so it was taken from a tree that did not yet hold this note. The record is mine;
the red is the tree's, and a tree whose default suite fails is not acceptable
under the rule this change lands. I did not rewrite the landed review text — a
review record must not be quietly edited after landing, and the edit is a
one-line change the lead should make with its own named run. Until then
`scripts/check-local.sh` is red too, whatever the AIGGP battery reported.

## Point 1 confirmed — the first-pass blocking path is closed

The exact record from the first pass now refuses, with the message naming the
rule:

```text
note.md names 'tests/test_slice_ledger.py', which is not GPU evidence: a GPU entry
is a row of a tracked GPU runner (scripts/run-gpu-tests.sh or
scripts/run-gpu-workload.sh) or a recorded battery result carrying <sha>
```

Probed at this tip against `evidence_error`: CPU `.py` refused, runner with no row
refused, real row accepted, non-runner `.sh` refused, absent
`scripts/run-gpu-workload.sh` refused as absent, `.md`/`.json`/`.txt` result
without the SHA refused, `.py::row` refused as not GPU evidence. The two forms
are implemented as claimed and both are bound to the accepted SHA. The residual
is R1 only.

## Point 2 confirmed — the new tests do the work

`python3 -B tests/test_slice_ledger.py` → `Ran 25 tests … OK`. All 21 prior tests
still pass; the four additions exist and pass:
`test_accept_refuses_a_cpu_test_file_as_the_gpu_leg` (my exact record, asserts
`is not GPU evidence`, the runner path in the message and the partition left
`in_review`), `test_accept_refuses_a_gpu_result_for_another_commit`,
`test_accept_refuses_a_gpu_row_the_runner_does_not_emit`,
`test_dropping_the_gpu_entry_rule_reddens_its_negative_test` and
`EvidenceBoundary.test_adjacent_headings_terminate_the_section`. The third
mutation control is genuine: `mutated()` now takes fragments, asserts each one
present then absent, and the test proves the CPU record is accepted once
`gpu_entry_error` is disabled and the entry class widened — so the negative test
measures that rule. What no test covers is R1's degenerate selector.

## Point 3 confirmed — the fixtures stopped teaching the hole

No `def gpu_fixture(): pass` remains anywhere. Both accepting fixtures and the
ledger fixture write `scripts/run-gpu-tests.sh` with a `row` function and emit
`row rows.request-id-join rows PASS`, then cite
`scripts/run-gpu-tests.sh::rows.request-id-join`. They still exercise the
accepting path: `test_accept_takes_a_record_that_names_both_legs` passes through
the same `accepted()` helper, and the protocol and workflow suites are OK.

## Point 4 confirmed — the boundary is right, and it is the landing instant

```text
2026-12-31T23:03:59Z -> findings: 0 GRANDFATHERED
2026-12-31T23:04:00Z -> findings: 2 reported
2027-01-01T00:00:00Z -> findings: 2 reported
2027-06-01T00:00:00Z -> findings: 2 reported
```

`EVIDENCE_RULE_FROM = "2026-12-31T23:04:00Z"`, and the comparison reads
`acceptance_stamp`, the partition's own last accept event, not `state["last"]`.
A later heartbeat no longer reddens an earlier accept (the boundary test sets
`last` to `2027-06-01` and still expects zero), and no future accept is
grandfathered. An accepted state with no accept event is skipped; that is safe
only because `replay_check` runs first and refuses an acceptance with no event —
[inspected], not measured.

## Point 5 confirmed — the findings are honest and correctly scoped

F2 is `landed pending accept` with the failure row and review commits named and
all ancestors of this tip; F1 the same for its owner branch; F3 still open; F4
records this package's own unexecuted GPU leg at the first-pass head with the lead
as owner and the standing battery at the landing commit as the resolution. That
is the row my first pass asked for and it is scoped no wider than the gap.
`proposal.md` now states the deliberate non-registration of the five requirement
ids and why. The status vocabulary ("landed pending accept", "open") is defined
in the file and is used consistently.

## Point 6 confirmed — gates at the tip

| Gate | Line | Result |
| --- | --- | --- |
| `python3 -B scripts/check-release.py` | `PASS count=1 limit=5 remaining=4 latest=v0.1.0-alpha.81 head=6a4d3dce1e75845b4024730c7d6c78a9286c972a next=v0.1.0-alpha.82` | PASS |
| `python3 -B .devgate/scripts/gen-checksums.py verify --repo .` | `gen-checksums: VERIFY OK — 125 checksums match` | PASS |
| `openspec validate --all --strict` | `Totals: 65 passed, 0 failed (65 items)` | PASS |
| `python3 -B scripts/slice_partitions.py --registry-ref HEAD check` | `gate-report: claim-ledger OK — 47 parents; 48 partitions; 0 finding(s)` | PASS |
| `cargo test --locked` | `test result: FAILED. 3 passed; 1 failed` (`citation_policy`) | **FAIL** (R2) |
| `cargo test --locked --all-features` | same single failure | **FAIL** (R2) |
| `cargo clippy --all-features --all-targets -- -D warnings` | `Finished dev profile` | PASS |
| `python3 -B tests/test_slice_ledger.py` | `Ran 25 tests … OK` | PASS |
| `python3 -B tests/test_collaborative_slices_protocol.py` | `OK` | PASS |
| `python3 -B tests/test_collaboration_workflow.py` | `OK` | PASS |

The alpha.81 ancestry refusal from the first pass is gone, as expected after the
merge; the window reads one change with four remaining. I did not re-run the
wrapped `check-local.sh` plus AIGGP battery: the AIGGP half needs the untracked
overlay at the new pin and I am not installing it, and the claimed
`23 OK / 7 FAIL / 2 NOT_RUN` is consistent with the QA note's own table and its
honest correction of the landing message's "31". I spot-checked the note rather
than the run, and say so: the battery result is [inspected] here, not [measured]
by me. The local half I did run, and it is red for R2.

## Tree movement after this measurement

The working copy changed while this pass was being written: `scripts/slice_partitions.py`
and `tests/test_slice_ledger.py` now carry an uncommitted `ROW_NAME` plus
`row_emitted` check. I measured it as it stands and it closes R1: `::s`, `::row`
and `::PASS` are refused as "not a row name", a real emitted row is accepted, and
an absent row is refused. That code is not at the reviewed commit, so the verdict
below stays pinned to the commit; when it lands with its own tests it resolves R1.
R2 is unchanged in the working copy, so the default suite is still red there.

## Tree movement after this measurement

The working copy moved again while this pass was written: an uncommitted
`family_list` now parses the `for <var> in …` list the family's `$var` names and
requires the leaf to be in it, refusing when the list is unparseable. Measured as
it stands: `fixtures.cuda.bigram` and `fixtures.cuda.residual` accept,
`fixtures.cuda.PASS`, `fixtures.cuda.the` and `fixtures.cuda.qwen36` refuse, and a
runner whose list cannot be parsed refuses rather than falling back to a word
match. That closes R4, but it is not at the reviewed commit, so the verdict stays
pinned to the commit; when it lands with its own refusal test the last open path
closes.

## What turns this to PASS

Anchor the row selector to a row the runner emits and pin it with its negative
test (R1); replace the abbreviated SHA on the committed review line with the full
forty characters and re-run the default suite (R2). Nothing else remains open on
this change.


---

# Third pass

- **Tip reviewed:** `5b41032975d300049e0c28be687b1913fb1a192b` (one commit on
  `6a4d3dce1e75845b4024730c7d6c78a9286c972a`), clean working tree.
- **Verdict: FAIL still.** Both round-two blockers are genuinely closed and the
  reconciliation is honest, but the second form of the GPU leg — the recorded
  battery result — cannot be satisfied at any accepted commit, so requirement 04's
  tooling-change scenario and F4's own resolution are unimplementable and nothing
  in the suite tests that branch as a pass. R3 below.
- Reviewer: independent. Worktree read only; the only write is this section, left
  uncommitted. No tag, ledger or box touched.

## R1 and R2 confirmed closed

End to end through the real `accept` CLI at this tip, with the four reproductions
I named in the last two passes:

```text
s          rc=1 state=in_review refused: … names 's', which is not a row name
e          rc=1 state=in_review refused: … names 'e', which is not a row name
row        rc=1 state=in_review refused: … names 'row', which is not a row name
PASS       rc=1 state=in_review refused: … names 'PASS', which is not a row name
rows.request-id-join  rc=0 state=accepted
rows.absent           rc=1 state=in_review refused: … the runner emits no such row
request-id            rc=1 state=in_review refused: … is not a row name
```

Against the real `scripts/run-gpu-tests.sh` at this tip, `check-cuda`,
`live-lane.LQ-009`, `build.cuda-binary`, `readiness.clean-tree` and
`rows.residency-format` all resolve through `ROW_NAME` plus `row_emitted`; a
shape-valid name the runner does not emit refuses. No shape-valid name sits in
the runner's comments or prose (`^\s*(row|fail)\s+` lines are all real emissions),
`fail <name>` lines are real rows of the battery, and case tricks are refused by
the shape. I found no remaining accepting path for GPU-untested work through the
runner form.

The mutation control is genuine, re-run outside the suite: copy `scripts/`, revert
`ROW_NAME` to `if False:` and `row_emitted` back to `selector not in source.stdout`,
and `::s` is accepted. `python3 -B tests/test_slice_ledger.py` is `Ran 28 tests …
OK`; the protocol and workflow suites are OK.

R2 is closed as measured, not as reported: `cargo test --locked` exit **0**, 111
`test result: ok` targets, zero `FAILED` or panicked lines, `citation_policy` 4
passed. Line 253 of this note carries the full
`cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`, and the diff over my first-pass text is
that one line and nothing else.

The reconciliation is honest and does not spin the false green: the commit names
the earlier PASS claim as false, names the pin citation as the red line, says the
pipeline's exit status went unread, and adds the separate fact that
`scripts/check-local.sh` cannot exit 0 while the seven documented baseline rows
exist because the AIGGP suite returns 1 on any FAIL. That is the correct reading
of both numbers.

## R3 — BLOCKING — the recorded-result form of the GPU leg cannot be satisfied

A GPU entry is accepted in exactly two forms. The runner form now works. The
result form requires the named `.md`/`.json`/`.txt`, read at the accepted commit,
to contain that same commit's first twelve hex characters. A commit's content is
fixed before its SHA exists, so no file inside commit C can contain `C[:12]`
short of a 48-bit collision. Measured in a throwaway repository at this tip:

```text
at c1, battery.md quotes another sha      -> refused: carries no GPU result for <c1>
at c2, battery.md quotes c1's full sha    -> refused: carries no GPU result for <c2>
```

and in this tree the standing evidence that F4 names as its closure,
`openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md`, carries
none of the tip's own prefix (0 occurrences), exactly as the arithmetic requires.

The consequences are concrete. Requirement 04 says a tooling change with no GPU
surface SHALL satisfy the leg with the standing battery result at that SHA, and
its scenario says the entry "resolves there"; it cannot. `CONTRIBUTING.md` and
`design.md` document that route for every tooling-only change and it cannot be
used. F4's resolution — "the standing GPU battery result at the landing commit is
recorded as the leg" — cannot be discharged, so under this change's own rule the
change cannot be accepted at all. The fail-closed direction hides it: the branch
only ever refuses. And no positive test exists for the branch — every test of it
is a refusal (`test_accept_refuses_a_gpu_result_for_another_commit`) — which is
the untested-path pattern the rule forbids, in the rule's own implementation.

The fix is small and testable: bind the result to a full SHA that the record
names and that is an ancestor of the accepted commit (or equal to it), instead of
requiring the accepted commit's own prefix, and add a positive test that a
recorded battery at an ancestor SHA satisfies the leg — plus a finding row for
the router's dynamic rows if they stay uncitable.

## Minor — dynamic fixture rows cannot be cited

`row "fixtures.cuda.$fixture"` expands at run time, so `fixtures.cuda.qwen36` is
shape-valid and never matches `row_emitted` (the script holds `$fixture`). That
refuses rather than accepts, so it is safe; it does mean a real executed row of
that family cannot be named until the runner emits a literal row per fixture.

## Gates at this tip

| Gate | Line | Result |
| --- | --- | --- |
| `cargo test --locked` (exit read) | `EXIT=0`, 111 `test result: ok`, 0 FAILED | PASS |
| `cargo test --locked --test citation_policy` | 4 passed, `no_abbreviated_sha_is_offered_as_a_pin … ok` | PASS |
| `python3 -B tests/test_slice_ledger.py` | `Ran 28 tests … OK` | PASS |
| protocol / workflow suites | `OK` / `OK` | PASS |
| independent revert of the row anchoring | `::s` accepted | control real |

Not re-run this pass: `check-release.py`, `gen-checksums.py verify`,
`openspec validate --all --strict`, clippy. Nothing in the one commit touches the
release window, the checksum set's subjects beyond `scripts/slice_partitions.py`
(and the checksum is regenerated in the commit), the spec items or the Rust
sources, and the previous pass measured all four green at the parent commit.

## What turns this to PASS

Bind the recorded-result form to an ancestor SHA with a positive test (R3). The
runner form, the boundary, the findings and the reconciliation are in order.

---

# Fourth pass

- **Tip reviewed:** `ec620df4620ca15cfea8f9920ff71ac726590e28` (one commit on
  `5b41032975d300049e0c28be687b1913fb1a192b`), clean working tree.
- **Verdict: FAIL still**, on one narrow accepting path inside the new dynamic
  row family (R4). R3 is closed and livable, and every gate I measured is green.
- Reviewer: independent. Worktree read only; the only write is this section, left
  uncommitted. No tag, ledger or box touched.

## R3 confirmed closed, and livable in both directions

Measured at this tip in a throwaway repository with the real runner copied in,
calling `evidence_error` exactly as `accept` does:

```text
ancestor full sha + "battery"      ACCEPTED
ancestor + a later accept commit   ACCEPTED
ancestor, no "battery" word        refused: … reports no battery result
no full sha (short sha only)       refused: … carries no full commit SHA
40-hex that is not a commit        refused: … is not a commit in this repository
one ancestor + one non-ancestor    refused: … is not an ancestor of the accepted commit
```

Every cited SHA is checked, not just the first, and the positive case that could
not exist before now exists as a test:
`test_accept_takes_a_gpu_result_for_an_ancestor_commit`. The ancestor mutation
control is genuine — I reverted the `merge-base --is-ancestor` line in a copy
myself and a non-ancestor result was then accepted. Requirement 04's paragraph and
both of its result scenarios, `CONTRIBUTING.md`, `design.md` and F4 all state the
ancestor rule, and each matches the code: full 40-hex, the battery named, every
SHA real and an ancestor of or equal to the accepted commit.

## R4 — BLOCKING — the dynamic family accepts a leaf that is not a row the runner emits

`row_emitted` gained a family rule: when the runner emits `<family>.$<var>`, any
selector `<family>.<leaf>` resolves if `leaf` appears as a whole word *anywhere*
in the runner's text. That is not the runner's list. Measured on the real
`scripts/run-gpu-tests.sh` at this tip:

```text
fixtures.cuda.bigram   ACCEPTED   (real: the loop runs bigram residual contextual)
fixtures.cuda.PASS     ACCEPTED   (not a fixture; the word occurs in the script)
fixtures.cuda.the      ACCEPTED   (not a fixture; the word occurs in the script)
fixtures.cuda.qwen36   refused    (not in this runner)
```

The real family loop is `for fixture in bigram residual contextual`. The
implementation never reads that list: `PASS`, `the`, `bash`, `fail`, `row`,
`gpu-0`, `cargo` and `revision` all resolve because they are words in the script
somewhere. So a record can name `fixtures.cuda.PASS` as its GPU row — a row the
battery never emits — and the partition is accepted with the GPU leg satisfied.
That is the one path this pass asked about, and it is open. The fix is small:
constrain the leaf to the list the family's `$var` iterates (harvest the
`for <var> in …` / array literal the family names), and add
`test_accept_refuses_a_dynamic_family_leaf_the_loop_does_not_list` with
`fixtures.cuda.PASS`. The single mutation control covers the ancestor rule and
the row anchoring but not this family rule; the family rule needs its own.

## The residual I am not failing on, named for the record

The result form asks the named `.md`/`.json`/`.txt` to contain the word
"battery" and full ancestor SHAs, and nothing more. Any tracked note that does
would serve — this review note itself contains both, so a partition accepted at
this tip could cite it as its GPU result. That is the attestation limit the rule
accepts by design (the pass states the word is meant to be satisfiable); it is
worth one sentence in the design so nobody reads it as proof of a run. A stricter
form would restrict the record path to an evidence directory, but I am not
treating it as a defect against the stated contract.

## Gates at this tip

| Gate | Line | Result |
| --- | --- | --- |
| `cargo test --locked` (exit read) | `EXIT=0`, 111 targets ok, 0 FAILED | PASS |
| `python3 -B tests/test_slice_ledger.py` | `Ran 33 tests … OK` | PASS |
| `openspec validate --all --strict` | `Totals: 65 passed, 0 failed (65 items)` | PASS |
| `gen-checksums.py verify --repo .` | `gen-checksums: VERIFY OK — 125 checksums match` | PASS |
| ancestor mutation control, re-run by me | non-ancestor accepted | control real |
| AIGGP suite, `DEVGATE_ROOT="$PWD/.devgate" bash scripts/run-aiggp-gates.sh` | `EXIT=1`, `totals: 23 OK, 7 FAIL, 2 NOT_RUN` | red on the documented baseline, not green |

The battery's seven red rows are the documented set at the same totals the QA
note records: completion-audit, semantic-scan, secret-scan, charset,
manifest-join, proof-gate and spec-index, with topology-hygiene and spec-state
NOT_RUN. The lane reports that rc and those totals rather than a pass, which is
the right reading of a suite that returns 1 while any FAIL row stands. The
proof-gate and audit row counts move with the tree, as they always do; nothing in
this commit adds a new red gate name.

## What turns this to PASS

Constrain the dynamic leaf to the list its `$var` iterates and pin it with a
refusal test (R4). R3, the runner anchoring, the boundary, the findings and the
gates are in order.

---

# Fifth pass — systematic enumeration of the accepting space

- **Tip reviewed:** `7ab17756ab288fa953ea05aff4205782226fc613` (one commit on
  `ec620df4620ca15cfea8f9920ff71ac726590e28`), clean working tree.
- **Verdict: FAIL**, but not for soundness. The accepting space is closed: no
  shape I could construct lets GPU-untested work through outside the two intended
  forms. The blocker is a crash (R5) that makes the gate traceback instead of
  refusing on ordinary record shapes — including this review note — so
  requirement 05's "exits nonzero with a message naming the partition" does not
  hold for them, and the parsed-list rule is still absent from the documents (R6).
- Reviewer: independent. Worktree read only; the only write is this section.
  Every row below is measured through `evidence_error` / `evidence_entries`, the
  functions `accept` calls, against a real commit holding the real runner, plus
  one end-to-end run through the accept CLI for R5.

## R4 confirmed closed

`fixtures.cuda.bigram` and `fixtures.cuda.residual` accept from the list
`for fixture in bigram residual contextual`; `fixtures.cuda.PASS`,
`fixtures.cuda.the`, `fixtures.cuda.unlisted` and `fixtures.cuda.qwen36` refuse;
a family whose list cannot be parsed refuses rather than matching a word. The new
mutation control is genuine: I replaced the list test with the old leaf word match
in a copy myself and `PASS`/`the` then accept, so the refusal test measures that
rule.

## The complete enumeration

### (a) Check-path leg

| Shape | Measured |
| --- | --- |
| `tests/test_fixture.py` | ACCEPT |
| `tests/test_fixture.py::Fixture.test_ok` | ACCEPT |
| `tests/test_fixture.py::Fixture.test_absent` | REFUSE (no such name in the file) |
| `tests/other.rs` | ACCEPT |
| `tests/test_fixture.txt` | REFUSE (not a test file) |
| `/tests/test_fixture.py` | REFUSE (rooted path) |
| `../tests/test_fixture.py` | REFUSE (traversal) |
| `tests/./test_fixture.py` | REFUSE (does not resolve via `git show`) |
| `tests//test_fixture.py` | REFUSE (does not resolve) |
| `tests/t<U+00EB>st.py` | REFUSE (not a test target) |
| `tests/dir.py` — a tree, not a blob | ACCEPT (**minor, named below**) |
| `tests/link.py` — a symlink, mode 120000 | ACCEPT (minor) |
| selector whose leaf appears only in a comment (`::Fixture.pass`) | ACCEPT (documented leaf rule) |
| selector with extra dots (`::test_ok.extra`) | ACCEPT (documented leaf rule) |

### (b) GPU runner rows

| Shape | Measured |
| --- | --- |
| `scripts/run-gpu-tests.sh::rows.request-id-join` | ACCEPT |
| `::check-cuda` | ACCEPT |
| `::live-lane.LQ-009` | ACCEPT |
| `::rows.X` (case) | REFUSE (not emitted) |
| `::"rows.request-id-join"` (quotes) | REFUSE (not GPU evidence) |
| `::fixtures.cuda.bigram` (dynamic, listed) | ACCEPT |
| `::fixtures.cuda.PASS` (dynamic, unlisted) | REFUSE |
| `::fixtures.cuda` (family only) | REFUSE |
| `scripts/run-gpu-tests.sh` (no row) | REFUSE (needs a row name) |
| `::s` (one letter) | REFUSE (not a row name) |
| `scripts/run-gpu-workload.sh::…` (absent) | REFUSE (absent at the commit) |
| `scripts/check-qwen36.sh::x` (real, not a runner) | REFUSE (not GPU evidence) |
| `SCRIPTS/run-gpu-tests.sh::…` | REFUSE (absent) |
| `::rows.request-id-join.extra` | REFUSE (not emitted) |

`row_emitted` cannot tell a real emission line from a `row …` line inside a
here-doc, but the only runner it reads is the tracked one, so reaching that state
requires landing the line in `scripts/run-gpu-tests.sh`, which is the same trust
as landing the runner.

### (c) Recorded results

| Shape | Measured |
| --- | --- |
| `.md` with a full ancestor SHA and "battery" | ACCEPT |
| `.json` with the same | ACCEPT |
| `.txt` with the same | ACCEPT |
| ancestor SHA, no "battery" word | REFUSE |
| one ancestor and one non-ancestor SHA | REFUSE (every SHA is checked) |
| a blob SHA | REFUSE (not a commit) |
| a tree SHA | REFUSE (not a commit) |
| upper-case SHA only | REFUSE (no full SHA) |
| "battery" only inside a comment | ACCEPT (by design, named below) |
| a test file as the result | REFUSE (not GPU evidence) |
| this review note as the result | **CRASH (R5)** |

### (d) Section parsing

| Shape | Measured |
| --- | --- |
| adjacent plain-text headings, no blank line | ACCEPT both legs |
| CRLF line endings | ACCEPT both legs |
| heading with trailing spaces | ACCEPT both legs |
| `**Tests executed:**` bold heading | ACCEPT both legs |
| the section twice, first entry bad | REFUSE (the bad entry is read) |
| a fenced example block above the real sections | **CRASH (R5)** |

## R5 — BLOCKING — the gate tracebacks instead of refusing on ordinary records

`evidence_entries` computes `line.lstrip("-*+ ").strip("`").split()[0]` for every
non-heading line in a section. A line that is only a fence, a horizontal rule or
a bullet — ```` ``` ````, `---`, `-`, `*` — strips to empty and the index raises:

```text
IndexError: list index out of range
  File "scripts/slice_partitions.py", line 122, in evidence_entries
```

Measured end to end through the accept CLI: a record with a fenced example block
above its real sections makes `accept` exit 1 with that traceback and no
`refused:` line, so requirement 05's "message naming the partition and the
missing section" is not met. It is fail-closed — no event is written — but the
same crash reaches `check()`, whose `except` list holds `Refused, ValueError,
KeyError` and not `IndexError`, so the claim-ledger gate would traceback rather
than report a finding. This is not exotic: a Markdown rule `---` inside a section
does it, and this review note is such a record, which is why the last row of
table (c) crashed. One guard (`if token:` after the strip, or try the split) and
one test — a record with a fenced block and a `---` above a valid pair of
sections — closes it.

## R6 — the parsed-list rule is in the code and the commit message only

`design.md`, `CONTRIBUTING.md` and requirement 04's scenarios say a GPU entry is
"a row of the tracked GPU runner"; none of them stated the dynamic rule the code
now implements (a leaf drawn from the list the family's `$var` iterates, and a
refusal when the list cannot be parsed). A contributor cannot learn from the
documents that `fixtures.cuda.bigram` is citable or that a family with an
unparseable list refuses. One sentence in each closes it; the wording otherwise
matches the code for the static row and ancestor forms.

## Named, not failed on

- A tree named `tests/dir.py` and a symlink both satisfy the check-path leg. Both
  are path-existence artefacts of the same rule that lets a whole test file stand
  as its own evidence; neither is GPU evidence and neither defeats the GPU leg.
- The result form needs only the word "battery" and full ancestor SHAs, so a
  record saying "battery: not run" passes. That is the attestation limit the rule
  accepts by design, named here so no reader takes it for proof of a run.

## Gates at this tip

| Gate | Line | Result |
| --- | --- | --- |
| `cargo test --locked` (exit read) | `EXIT=0` | PASS |
| `python3 -B tests/test_slice_ledger.py` | `Ran 36 tests … OK` | PASS |
| `openspec validate --all --strict` | `Totals: 65 passed, 0 failed (65 items)` | PASS |
| `gen-checksums.py verify --repo .` | `VERIFY OK — 125 checksums match` | PASS |
| `check-release.py` | `PASS count=4 limit=5 remaining=1 latest=v0.1.0-alpha.81 next=v0.1.0-alpha.82` | the window is a landing, not a defect |
| family mutation control, re-run by me | `PASS`/`the` accept once the list rule is reverted | control real |

## What turns this to PASS

Close R5 with the guard and its test, and state the parsed-list rule in
`design.md`, `CONTRIBUTING.md` and the requirement scenarios (R6). The accepting
space itself is closed at this commit; nothing there needs another change.


---

# Sixth pass — R5 and R6 delta

- **Tip reviewed:** `34e623215d1ba4f3ab2f5dbcb9932eeedc64e61d`, clean working tree.
- **Verdict: FAIL**, on one sentence in `design.md`. R5 is closed and survived
  every adversarial shape I could build. R6 is two of its three statements.
- Scoped to the delta only; the accepting space was confirmed closed in the fifth
  pass and nothing in these commits touches it.

## R5 confirmed closed, adversarially

The guard is at `scripts/slice_partitions.py:124` and the audit wrapper at `:267`.
Every shape below was run end to end through the accept CLI; the last column is
what a reviewer sees.

| Record shape | rc | Traceback | Message |
| --- | --- | --- | --- |
| fenced block over the section | 1 | no | `refused: PT-0001 is unclaimable: …names '```', which is not a test file` |
| horizontal rule `---` | 1 | no | `…names '---', which is not a test file` |
| bare bullet `-` | 1 | no | `…names '-', which is not a test file` |
| empty section | 1 | no | `…no executed tests are named` |
| whitespace-only section | 1 | no | `…no executed tests are named` |
| backticks and quote runs only | 1 | no | `…names '````', which is not a test file` |
| 9,000-character entry | 1 | no | `…names tests/aaa…` |
| an embedded control character | 1 | no | `…names 'tests/test\x07fixture.py'` |
| CRLF with a fence | 1 | no | `…names '```'` |
| section closed by the next heading | 1 | no | `…no executed tests are named` |
| 10,000 entries, all valid | 0 | no | accepted |

`evidence_findings` reports and never raises: with `evidence_error` replaced by a
stub that raises, it returned two findings —
`PT-0001: evidence audit failed on review.md: injected audit failure` — instead of
propagating. The live registry still replays clean:
`gate-report: claim-ledger OK — 47 parents; 48 partitions; 0 finding(s)`.

## R6 — two of three; `design.md` still contradicts the code for a family row

Requirement 04 gained the scenario *a dynamic family row names a leaf the runner
lists*, and `CONTRIBUTING.md` states the loop-list rule and the refuse-on-unparsed
rule. `design.md` was not touched in `809b6e7` and its GPU-entry bullet still says:

> a row of a tracked GPU runner (… where the name matches the runner's own row
> shape and the runner has a `row <name>` or `fail <name>` line for it at the
> accepted commit)

A dynamic family leaf has no such line — the runner has `row "fixtures.cuda.$fixture"`
— and the code accepts `fixtures.cuda.bigram`. The implementation note therefore
says "refused" where the gate accepts, which is the doc-narrower-than-code drift
this pass asked to close. One sentence matching the other two documents closes it:
*"or a leaf the runner lists in the `for <var> in …` the family's `$var` names; a
family whose list cannot be parsed is refused"*.

## Gates and cadence at this tip

| Gate | Line | Result |
| --- | --- | --- |
| `cargo test --locked` (exit read) | `EXIT=0` | PASS |
| `python3 -B tests/test_slice_ledger.py` | `Ran 38 tests … OK` | PASS |
| `openspec validate --all --strict` | `Totals: 65 passed, 0 failed (65 items)` | PASS |
| `gen-checksums.py verify --repo .` | `VERIFY OK — 125 checksums match` | PASS |
| `check-release.py` | `FAIL: cadence overrun: count=7 since v0.1.0-alpha.81 reached limit=5; create v0.1.0-alpha.82 now, without rewriting history` | the landing condition, not a defect |

The cadence row is the expected one: the window is over its limit and this branch
is the `v0.1.0-alpha.82` release record, so the gate is telling the lead to cut
the tag, not reporting a fault in the change.

## What turns this to PASS

Add the family-row sentence to the `GPU entry` bullet in `design.md`. R5 needs
nothing further, and no accepting path remains.
