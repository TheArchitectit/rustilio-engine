# Open findings register — test-evidence-discipline

This register is the blocking note CLAUDE.md asks for when a record serves no
claimable partition. Four rows are tracked here at the introduction of the
tested-before-done rule: three gate-integrity gaps found before it landed, and
the package's own unexecuted GPU leg. Each has a named owner and resolution
criteria; none may be paraphrased as a footnote, as a pending GPU row or as
deliberately not tested.

Why this form: the repository has no in-tree open-findings register.
`.guardrails/failure-registry.jsonl` is the AIGGP append-only register for
*defects that are already fixed*, and it is not the place for an open gap.
`collab block` blocks a claimed partition, and none of these gaps is a claimed
partition. So the blocking note lives with the change that requires it, on a
short-lived work branch, and is cited from the traceability table.

Labels follow `CONTRIBUTING.md`. Each row names the revision it was read at and
the command it rests on. Status words are exact: **landed pending accept** means
the fix is on `main` and the acceptance is the lead's, not this lane's; **open**
means nothing has landed. A row closes with the landed SHA and the named executed
test at that SHA; the lead flips it, the earlier line is never edited, and an
owner-side commit that has not landed is not a resolution.

| ID | Finding | Label | Owner | Status and resolution criteria |
| --- | --- | --- | --- | --- |
| F1 | The served row's request-id join key was unproven end-to-end: the backend adapter's served facts carried the placeholder `"-"` (`request_facts` at `src/local_chat_api.rs:213,240`) and no executed test proved a served row joins a client row | [inspected] at `a9763a64c90152da9cdc9ff13cb824048a2ba531`; `grep -n "report_served\|request_facts" src/local_chat_api.rs` | `work/2026-12-31-reqid-join`, fix `173c307` | **landed pending accept** once the lead accepts the owner branch at the landed SHA; the row stays here until then. Resolution: every served row carries the admitted request id in place of the placeholder, with a named test for the stream, tool and json shapes |
| F2 | `scripts/check-release.py` collapse: two main-side releases arriving in ONE merge collapsed to one arrival position, so the second was refused | [inspected] at `a9763a6`; `openspec/changes/product-evidence/reviews/2026-12-31-release-gate-note.md` | `work/2026-12-31-n1-merge`, fix `5c3b215` | **landed pending accept** at `5c3b215`, with its failure row and review at `893366c` and `cd8ac69`, all ancestors of HEAD. Resolution: a merge carrying two main-side release tags is counted at two positions and validated, with a named test for the double-arrival case; the acceptance is the lead's |
| F3 | `tests/test_release.py` and `tests/test_prevention.py` exceed the 600-line test cap on reasoned overrides | [measured] at `a9763a6`; `wc -l tests/test_release.py tests/test_prevention.py` | lead, open | **open**. Resolution: both files are split into per-surface modules under the cap, the `scope.json` overrides are removed, and every moved test keeps its name and floor |
| F4 | This package's own GPU leg is unexecuted: no GPU test has run at the landings of this change, so the behavior it changes is claimed with one leg | [measured] at `380064577e75a9ab0e0bcba380d04423db3926f0`; the commit message records `GPU tests executed: NOT_RUN` | lead | **open**. Resolution: a battery result carrying the full SHA of an ancestor of the landing commit, run under `docs/GPU-TEST-PROCEDURE.md`, is recorded as the leg; until then this change claims no GPU evidence for itself and no qualification |

No row here is a waiver, and no row is closed by prose. An executed test with a
named target at the closing commit is the only thing that closes one.
