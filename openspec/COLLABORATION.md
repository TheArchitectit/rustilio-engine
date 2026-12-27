# Collaboration guide — openspec work sets

This is the working agreement for contributing to the openspec program,
starting with `local-inference-2026`. It is documentation only. Picking up a
set authorizes the work that the set's brief describes and nothing else.

## The maps

- **Route and dependency map:** [`local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) — the ordered stages, their dependencies and exit gates.
- **Traceability map:** [`local-inference-2026/traceability.md`](changes/local-inference-2026/traceability.md) — requirement headings, tasks and evidence.
- **Claim index:** [`local-inference-2026/sets.md`](changes/local-inference-2026/sets.md) — the live state of every claimable set.
- **Work queue:** [`local-inference-2026/tasks.md`](changes/local-inference-2026/tasks.md) and each child change's `tasks.md`.
- **Briefs:** `sprints/` in the umbrella and in each child change.

A child change under `changes/product-*/` is the runbook for its sets. A
capability spec under `changes/product-*/specs/` is the requirement delta. A
box in `tasks.md` is checked only by the sprint that produced its evidence.

## What a set is

A set is one sub-sprint row in [`sets.md`](changes/local-inference-2026/sets.md),
for example `P0.1a` or `P1.2`. A set has an entry dependency, deliverables,
an exit gate and exactly one capability. Sets are the unit of claiming,
branching and review. Do not claim a stage as a whole; claim the sub-sprint
you will finish.

## Claim before you work

```text
Before changing anything for a slice:
  bash scripts/claim-set.sh <SET-ID> --agent <session-id> --operator <github-login>
Any nonzero exit means stop: do not work on that slice.
See what is taken: python3 scripts/claims-status.py
Other commands (works on every branch):
  git show origin/main:scripts/slice_ledger.py | python3 - next
  git show origin/main:scripts/slice_ledger.py | python3 - heartbeat <ID> --agent <session-id>
  git show origin/main:scripts/slice_ledger.py | python3 - submit <ID> --agent <session-id> --evidence <paths>
  git show origin/main:scripts/slice_ledger.py | python3 - release <ID> --agent <session-id> --reason "<why>"
A different session accepts: ... accept <ID> --agent <reviewer-id> --note <reviewer-note-path>
Send a heartbeat at least daily on long work. Add "Slice: SL-nnnn" to commit messages.
Agent ids must not contain host or infrastructure names; the ledger is public.
```

Claims go straight to the ledger: `claim-set.sh` writes one commit on the
`slice-ledger` branch and pushes it immediately, so there is no claim file to
merge and no claim to wait on. A claim is not ownership of the capability spec;
changing a requirement needs its own change package and review. Owner and
reviewer are roles, not named assignees; the writer and the reviewer are
different sessions.

## Branch and pull request rules

- **README and other documentation-only updates do not need a pull request.**
  Push them straight to the base branch. Keep them small and honest.
- A change that touches `sets.md`, a claim record, `tasks.md` or
  `traceability.md` still goes through the sync gate and the review rules below.
- Work from a fresh clone. The history was rewritten once; a stale clone that
  pushes can bring removed content back.
- Branch naming: `work/<set-id>-<slug>`, for example `work/p01b-manifest`.
- Base the branch on the branch that carries the change package, usually
  `research/alternate-driver-support`.
- Never force-push a shared branch, never rewrite history, and never change
  repository visibility as part of a set.
- Never commit private notes, credentials, model weights or infrastructure
  names. The topology gate is the check; its deny-list lives outside the
  repository.

## The artifact shape

A new openspec change carries:

| File | Purpose |
| --- | --- |
| `proposal.md` | Why, what changes, impact and non-claims |
| `design.md` | Decisions, interfaces, tradeoffs |
| `sprint-plan.md` | Route, dependencies, exit and stop gates |
| `tasks.md` | The work queue; a checked box links its evidence |
| `traceability.md` | Requirement, task, evidence and open gap |
| `specs/<capability>/spec.md` | Requirement delta with scenarios |
| `sprints/<n>-<name>.md` | Sub-sprint runbook: entry, deliverables, checks, evidence |

A set inside an existing change updates the files it touches and adds its
evidence next to the artifact it supports. A document is not a measurement.

## Evidence and gates

- Label every fact `measured`, `inspected`, `inferred` or `unverified`.
- Gates are tri-state: `PASS`, `FAIL`, `NOT_RUN`. There is no `SKIP`, no blank
  and no implied pass. `PASS` needs captured output at the recorded head.
- `NOT_RUN` names a blocker, an owner role and an expiry. `BLOCKED` is a
  workflow status, not a gate value.
- No retry-to-pass. A changed experiment is a new row with both values; the
  earlier result stays on record.
- Targets are declared before results. A target written after a result is
  invalid.
- Safety bounds are part of the evidence: no LLM use, no device or driver
  action, no model read or run, and no download unless a set explicitly
  authorizes it and names the approval.

## Review

1. The writer produces the artifact and its evidence.
2. An independent reviewer, in a different session, reads the artifact and
   re-checks the evidence against the specs and briefs.
3. The reviewer returns `PASS`, `PASS WITH FINDINGS` or `FAIL`, with file and
   line references for every finding.
4. The writer records the verdict in a reviewer note under the change's
   `reviews/` directory and links it from `tasks.md` and `traceability.md`.
5. A task box is checked only after the reviewer records the verdict.

An audit verdict of `PASS WITH FINDINGS` is not a fourth gate state. Affected
gates stay `FAIL` or `NOT_RUN` until the findings are addressed.

## Completing a set and updating the maps

In the same diff as the evidence:

1. Check the set's task boxes with evidence links.
2. Update the `Claim` and `State` columns in `sets.md`.
3. Update the route table state and the traceability rows for the capability.
4. If the set changes a requirement, add the change package and link it.

A plan document is not a completion claim. A missing child file is a planning
gap, not permission to collapse the capability.

## Map synchronization rules

The maps are the contract. They must agree with the work at all times, and the
agreement is machine-checked.

1. **MUST** claim a set before working on it. The claim is one commit on the
   `slice-ledger` branch, created and pushed by `scripts/claim-set.sh` before
   any other change.
2. **MUST** keep `sets.md`, the claim record, `tasks.md` and `traceability.md`
   in the same diff as the evidence they describe. A state change without its
   evidence is a finding.
3. **MUST** check a task box only with a linked evidence artifact and a
   recorded reviewer verdict. The writer does not audit their own work.
4. **MUST** mark a set `complete` only when its claim carries `reviewer_note`
   and `evidence`, and the route and traceability rows are updated.
5. **MUST** name a blocker, an owner role and an expiry on any `blocked` claim.
6. **MUST NOT** leave two live claims on one set. Release a set you abandon
   with `release <ID> --reason`, and release a claim that has gone idle past
   the stale window (48 hours, PROPOSED). The ledger keeps every event.
7. **MUST NOT** edit a claim that is not yours, and **MUST NOT** mark a set
   `complete` while any of its task boxes are unchecked.
8. **MUST** run the sync gate before pushing:

   ```sh
   python3 scripts/check-openspec-sync.py --repo .
   ```

   It emits the uniform `gate-report: openspec-sync ...` line and fails on any
   drift between the sets index, the claims and the maps. The local gate
   (`scripts/check-local.sh`) runs it, and CI runs it on the default branch
   once the maps are there.

A missing map is `NOT_RUN` with a reason, never a silent pass. If the check
disagrees with reality, fix the record; do not weaken the check.

## Roles

| Role | Responsibility |
| --- | --- |
| Writer | Produces the artifact and evidence for one set |
| Reviewer | Independent audit; returns a verdict and findings |
| Owner role | Named in the brief; accountable for the set's decision |
| Maintainer | Merges, keeps the maps current, and protects the gate contract |

## Questions

If a set's brief, spec or map disagree, stop and record the disagreement in
the set's `tasks.md` as an open gap with a named blocker. Do not resolve a
conflict by weakening a gate or by inventing a result.
