# Collaboration guide — openspec work sets

This is the working agreement for contributing to the openspec program,
starting with `local-inference-2026`. It is documentation only. Picking up a
set authorizes the work that the set's brief describes and nothing else.

## The maps

- **Route and dependency map:** [`local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) — the ordered stages, their dependencies and exit gates.
- **Traceability map:** [`local-inference-2026/traceability.md`](changes/local-inference-2026/traceability.md) — requirement headings, tasks and evidence.
- **Slice registry:** [IDs and dependencies](slices/registry.jsonl), [scope](slices/slice-scope.md) and [generated tracking snapshot](slices/tracking.md). Only the protected `slice-ledger` event log is live.
- **Work queue:** [`local-inference-2026/tasks.md`](changes/local-inference-2026/tasks.md) and each child change's `tasks.md`.
- **Briefs:** `sprints/` in the umbrella and in each child change.

A child change under `changes/product-*/` is the runbook for its sets. A
capability spec under `changes/product-*/specs/` is the requirement delta. A
box in `tasks.md` is checked only by the sprint that produced its evidence.

## What a set is

A set is the alias of one registered slice,
for example `P0.1a` or `P1.2`. A set has an entry dependency, deliverables,
an exit gate and exactly one capability. Sets are the unit of claiming,
branching and review. Do not claim a stage as a whole; claim the sub-sprint
you will finish.

Product inference is GPU-only on open GGUF weights. A CPU result in a set is
test-phase evidence (fixtures, prototypes, the independent oracle), never a
product backend, serving mode or fallback; RAM and SSD staging inside a run is
in scope.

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
update the existing capability and obtain independent review for a requirement change. Owner and
reviewer are roles, not named assignees; the writer and the reviewer are
different sessions.

## Branch and pull request rules

- **README and other documentation-only updates do not need a pull request.**
  Push them straight to `main`. Keep them small and honest.
- A change that touches `sets.md`, a claim record, `tasks.md` or
  `traceability.md` still goes through the sync gate and the review rules below.
- Work from a fresh clone. The history was rewritten once; a stale clone that
  pushes can bring removed content back.
- Branch naming: `work/<set-id>-<slug>`, for example `work/p01b-manifest`.
- `main` is the **only integration branch**. Use one clean checkout per person
  or agent session. The claim helper starts a fresh work branch from fetched
  `origin/main`; choose `--slug` if a local name exists. Never switch someone
  else's checkout. Keep the original checkout and local handle for a live claim.
- For rebuilds follow the authoritative
  [Before every rebuild](../CONTRIBUTING.md#before-every-rebuild) section. Each
  person or session owns one clean checkout, its claim, a writable Rustup and
  Cargo home, its own explicit `NVDRIVER_SOURCE` clean clone and its own target
  directory; never share any of them. Every rebuild is one wrapped run,
  `python3 -B scripts/rebuild.py -- COMMAND`.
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
5. The reviewer records the verdict; the reviewer and writer do not tick. The
   independent post-commit audit owns every task tick.

An audit verdict of `PASS WITH FINDINGS` is not a fourth gate state. Affected
gates stay `FAIL` or `NOT_RUN` until the findings are addressed.

## Completing a slice

1. Keep evidence, task scope, route and traceability changes together. Push
   work for review and verify the remote SHA. Submit the pushed commit and
   evidence paths from the claiming checkout. Blocked work needs a blocker,
   owner role and expiry. Heartbeat daily; release abandoned work with a reason.
   Never take over, release or edit another session's claim.
2. The independent reviewer checks the submitted revision and records the
   verdict; the post-commit audit owns evidence-backed task ticks. Do not accept
   with open slice tasks.
   Integrate the evidence and reviewer note into `main`. After fetching, the
   reviewer accepts with `--commit origin/main` at the reviewed integration SHA
   (or specify its exact SHA), `--note` and their own `--agent` identity.
3. The protected `slice-ledger` branch stores events, not code. Never merge,
   rewrite or manually edit it or its generated board. The [old set index](changes/local-inference-2026/sets.md)
   and [claim files](claims/README.md) are frozen audit inputs, not queues.
   Refresh the tracking snapshot from fetched refs with
   `python3 -B scripts/slices-tracker.py > openspec/slices/tracking.md`.
4. Before pushing, run `python3 -B scripts/check-openspec-sync.py --repo .`
   for archival consistency, `python3 -B scripts/slice_ledger.py check` for
   live state, and the full local and AIGGP checks in `CLAUDE.md`.
   Missing inputs mean `NOT_RUN`, not success. Fix drift at its source.

## Roles

| Role | Responsibility |
| --- | --- |
| Writer | Produces the artifact and evidence for one set; never ticks a box |
| Reviewer | Independent audit; returns a verdict and findings; never ticks a box |
| Owner role | Named in the brief; accountable for the set's decision |
| Maintainer | Merges, keeps the maps current, and protects the gate contract |

The independent post-commit audit owns every task tick, after the commit lands.

## Questions

If a set's brief, spec or map disagree, stop and record the disagreement in
the set's `tasks.md` as an open gap with a named blocker. Do not resolve a
conflict by weakening a gate or by inventing a result.
