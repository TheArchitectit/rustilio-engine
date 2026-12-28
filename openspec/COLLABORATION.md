# Collaboration guide — openspec work sets

This is the working agreement for contributing to the openspec program,
starting with `local-inference-2026`. It is documentation only. Picking up a
set authorizes the work that the set's brief describes and nothing else.

## The maps

- **Route and dependency map:** [`local-inference-2026/sprint-plan.md`](changes/local-inference-2026/sprint-plan.md) — the ordered stages, their dependencies and exit gates.
- **Traceability map:** [`local-inference-2026/traceability.md`](changes/local-inference-2026/traceability.md) — requirement headings, tasks and evidence.
- **Slice registry:** [IDs and dependencies](slices/registry.jsonl), [partitions](slices/partitions.jsonl), [scope](slices/slice-scope.md) and [generated tracking snapshot](slices/tracking.md). Only the claim ledger (the ref `refs/claims/ledger`) is live.
- **Work queue:** [`local-inference-2026/tasks.md`](changes/local-inference-2026/tasks.md) and each child change's `tasks.md`.
- **Briefs:** `sprints/` in the umbrella and in each child change.

A child change under `changes/product-*/` is the runbook for its sets. A
capability spec under `changes/product-*/specs/` is the requirement delta. A
box in `tasks.md` is checked only by the sprint that produced its evidence.

## What a set is

A set is the alias of one registered slice,
for example `P0.1a` or `P1.2`. A set has an entry dependency, deliverables,
an exit gate and exactly one capability. Claim a [partition](slices/partitions.jsonl)
for implementation. A slice is never claimed: its state is derived, accepted
when its registry baseline says accepted or every one of its partitions is
accepted, otherwise proposed. The reviewed mappings live in
`scripts/partition-scopes.py`; run it with `--write` only for a reviewed scope
change, never renumber a live ID or regenerate the parent registry. The claim
ledger already exists.

Product inference is GPU-only on open GGUF weights. A CPU result in a set is
test-phase evidence (fixtures, prototypes, the independent oracle), never a
product backend, serving mode or fallback; RAM and SSD staging inside a run is
in scope.

## Claim before you work

Follow the [agent handoff](../docs/HANDOFF.md), including its separate agent and subagent check-ins.
Use `python3 -B scripts/collaboration.py status` to see holders, sessions and blockers;
`next` lists eligible PTs. Run `python3 -B scripts/collaboration.py checkout PT-nnnn --agent <id>`
before editing. It generates the branch name `work/<YYYY-MM-DD>-pt-nnnn-<claim handle>`
and opens that branch; the name is never chosen, so `--slug` is refused with exit 2. A nonzero
exit means stop. Keep the claim handle in this checkout,
use public session labels, heartbeat daily and include `Slice: SL-nnnn` in commits.
Only a partition is claimable; a slice alias or `SL-nnnn` is refused with exit 2.
There is no integration claim.

Never leave a commit local-only. Push the work branch, verify its exact SHA, submit
with `check-in` and obtain independent review. The lead uses
`bash scripts/finish-work.sh work/<branch> <reviewed-full-sha>` after checks to land
on `main` and retire the branch. Keep any unmerged or advanced tip and report it.
A branch that will not land is closed with
`bash scripts/retire-work.sh work/<branch> <full-sha> --abandon` after its claim
is released; the dropped SHA is cited in the release reason or audit record.
The claim ledger at `refs/claims/ledger` is append-only: never rewrite, force-push
or delete it, and never edit its generated boards by hand. A claim does not
authorize device or model work.

## Where claim state lives, and how to read it

Claim state is on one git ref, `refs/claims/ledger`. It is a ref, not a branch,
so it is never under `refs/heads/` and `git branch` never lists it. Its commit
tree keeps the layout the tools write: `partitions/<PT>.jsonl`,
`events/<SL>.jsonl` (read-only legacy history), `PARTITIONS.md` and `BOARD.md`.
History is append-only: each new commit has the previous tip as its parent and
is pushed plainly; a lost push race is refetched, revalidated and retried.

A clone does not fetch this ref by default. Read it explicitly:

```sh
git fetch origin +refs/claims/ledger:refs/claims/ledger
python3 -B scripts/collaboration.py status     # holders, sessions, blockers
python3 -B scripts/collaboration.py next       # eligible partitions
git show refs/claims/ledger:BOARD.md           # generated slice board
git show refs/claims/ledger:PARTITIONS.md      # generated partition board
python3 -B scripts/slice_ledger.py check       # replay gate: 0 OK, 1 FAIL, 3 NOT_RUN
```

A missing claim ref is `NOT_RUN` or a refusal, never an empty pass.

## What was retired

The `slice-ledger` branch is retired: it is deleted when the lead performs
the release migration below, and until then it is history only. Slice-level
(SL) claims are retired: the
integration claim that used to close a slice after its partitions is removed,
and no tool writes a new `events/<SL>.jsonl` line. The old branch, its root and
tip commits and a full event index are archived read-only in
[docs/collaboration/claim-ledger-record.md](../docs/collaboration/claim-ledger-record.md).
Legacy SL events stay readable for history and for the replay gate, and are
never extended. `scripts/claim-set.sh` is deleted; use the partition flow below.

The remote migration is performed by the lead at release, not by contributors.
After it, readers must fetch the ref explicitly as shown above.

## Branch and pull request rules

- **README and other documentation-only updates do not need a pull request.**
  Use the same short-lived work branch and verified landing sequence.
- A change that touches `sets.md`, a claim record, `tasks.md` or
  `traceability.md` still goes through the sync gate and the review rules below.
- Work from a fresh clone. The history was rewritten once; a stale clone that
  pushes can bring removed content back.
- Branch naming: every branch under `work/` is dated in its name. A claim
  opens `work/<YYYY-MM-DD>-<claimed id>-<claim handle>`, for example
  `work/2026-12-28-pt-0001-87ae2e9e8cb2`; the claim generates the name and it is
  never chosen, so `--slug` is refused. Other short-lived work uses
  `work/<YYYY-MM-DD>-<label>`, for example `work/2026-12-28-manifest`.
- No `work/` branch is left open. Every one is closed by
  `scripts/finish-work.sh` when it lands, or by `scripts/retire-work.sh` with
  `--abandon` once its claim is released. `scripts/check-work-branches.py`
  reports leftovers: an undated name, a claim name without a live claim, a
  landed branch still open, or a branch open for more than ten days.
- `main` is the **only integration branch**. Use one clean checkout per person
  or agent session. The claim helper starts a fresh work branch from fetched
  `origin/main`. Never switch someone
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
   reviewer accepts with `--commit <submitted-full-sha>` at the exact revision
   submitted for review (never a moving branch), `--note` and their own `--agent` identity.
3. The claim ledger (`refs/claims/ledger`) stores events, not code. It is one
   ref, never a branch. Never merge, rewrite or manually edit it or its
   generated boards; each write appends a commit to the previous tip. The
   [old set index](changes/local-inference-2026/sets.md)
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
