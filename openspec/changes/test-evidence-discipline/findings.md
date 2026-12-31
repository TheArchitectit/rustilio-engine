# Open findings register — test-evidence-discipline

This register is the blocking note CLAUDE.md asks for when a record serves no
claimable partition. Three gate-integrity gaps are known at the introduction of
the tested-before-done rule. Each is tracked here with a named owner and
resolution criteria; none is fixed by this change, and none may be paraphrased
as a footnote, as a pending GPU row or as deliberately not tested.

Why this form: the repository has no in-tree open-findings register.
`.guardrails/failure-registry.jsonl` is the AIGGP append-only register for
*defects that are already fixed*, and it is not the place for an open gap.
`collab block` blocks a claimed partition, and none of these gaps is a claimed
partition. So the blocking note lives with the change that requires it, on a
short-lived work branch, and is cited from the traceability table.

Labels follow `CONTRIBUTING.md`. Each row names the revision it was read at and
the command it rests on. An owner closes a row by landing the fix with its own
named executed test in the same change; the lead flips the row to resolved at
that landing and appends the measured line here. The earlier line is never
edited, and an owner-side commit that has not landed is not a resolution.

| ID | Finding | Label | Owner | Resolution criteria |
| --- | --- | --- | --- | --- |
| F1 | The served row's request-id join key is unproven end-to-end: `report_served` does pass the real id, but the backend adapter's served facts carry the placeholder `"-"` (`request_facts` at `src/local_chat_api.rs:213,240`), and no executed test proves a served row joins a client row at this SHA | [inspected] at `a9763a64c90152da9cdc9ff13cb824048a2ba531`; `grep -n "report_served\|request_facts" src/local_chat_api.rs` | `work/2026-12-31-reqid-join`; owner-side fix commit `173c307` on that branch, unlanded at this head | every served row carries the request id it answers in place of the placeholder, and a named test asserts the reported id equals the request's id for the stream, tool and json shapes. OPEN until the lead lands `173c307`; the fix is not counted here |
| F2 | `scripts/check-release.py` collapse: two main-side releases arriving in ONE merge collapse to one arrival position, so the second is refused | [inspected] at `a9763a6`; `openspec/changes/product-evidence/reviews/2026-12-31-release-gate-note.md` | `work/2026-12-31-n1-merge`; owner-side fix commit `893366c` on that branch, unlanded at this head | a merge carrying two main-side release tags is counted at two positions and validated, with a named test for the double-arrival case. OPEN until the lead lands `893366c` |
| F3 | `tests/test_release.py` (810 lines) and `tests/test_prevention.py` (775 lines) exceed the 600-line test cap on reasoned overrides | [measured] at `a9763a6`; `wc -l tests/test_release.py tests/test_prevention.py` | lead, open | both files are split into per-surface modules under the cap, the `scope.json` overrides are removed, and every moved test keeps its name and floor |

No row here is a waiver, and no row is closed by prose. Two of the three have an
owner-side fix on a branch that this lane neither reads as landed nor re-tests;
the lead flips them at their landings, and an executed test with a named target
at the landing commit is the only thing that closes one.
