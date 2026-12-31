# Collaboration guide — openspec work sets

This is the working agreement for contributing to the openspec program,
starting with `local-inference-2026`. It is documentation only. Picking up a
set authorizes the work that the set's brief describes and nothing else.

Work is claimed at the level of a **partition** (`PT-nnnn`), and every claim,
submission, rejection and acceptance is recorded in one place: the **claim
ledger**, the git ref `refs/claims/ledger`. This guide covers the maps, the
claim rules, the ledger and how to read it, the life of a partition, and the
review and landing sequence.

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
for implementation. A slice is never claimed: its state is derived. It reads
accepted when its registry baseline says so, when its archived slice-level
events end in acceptance, or when it has at least one partition and every one
is accepted; otherwise it reads proposed. The reviewed mappings live in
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

## The claim ledger

Claim state lives on one git ref, `refs/claims/ledger`. A ref is a name that
points at a commit. This one is not a branch: it is not under `refs/heads/`,
so `git branch` never lists it, it cannot be checked out by accident, and
nothing can be merged into it. The repository's code history and its claim
history are separate.

### What it stores

The commit tree of the ref holds one file per claimed unit and two generated
boards. Nothing in it is code.

| Path | Content | Written by |
| --- | --- | --- |
| `partitions/PT-nnnn.jsonl` | One JSON event per line: every claim, check-in, submission, review, block, release and session event of that partition | The partition tools |
| `events/SL-nnnn.jsonl` | Slice-level events from before partitions existed. Read-only history | Nothing: no tool appends to these |
| `BOARD.md` | The slice board: one row per slice, its derived state and what it waits on | Every write |
| `PARTITIONS.md` | The partition board: state, holder, last activity and what each partition waits on, plus active agent sessions | Every write |

### How a write works

1. The tool fetches the current tip of the ref from the remote and replays
   every event, so eligibility is judged against the latest state.
2. It builds one new commit whose parent is that tip, with the new event
   appended and both boards regenerated.
3. It pushes plainly to `refs/claims/ledger`. It never force-pushes.
4. If another writer reached the remote first, the push is rejected as
   non-fast-forward. The tool fetches the new tip, validates again and retries;
   after five rejections it stops and claims nothing.
5. After a successful push it reads the remote ref again and must find the
   commit it pushed. If the ref holds anything else, it stops with an error.

Because every commit names the previous tip, the history can only grow. The
replay gate refuses a rewritten event log, a merge commit in the ledger, an
event that does not match its file, and a hand-edited ref.

The old ledger branch had a hosting-service rule against force-push and
deletion. Branch rules do not cover this ref, so that protection now comes
from the tools and the replay gate. Never force-push or delete the ref.

### How to read it

A clone does not fetch this ref, so fetch it by name first:

```sh
git fetch origin +refs/claims/ledger:refs/claims/ledger
python3 -B scripts/collaboration.py --human status   # holders, sessions, blockers
python3 -B scripts/collaboration.py next             # partitions you may claim
git show refs/claims/ledger:BOARD.md                 # generated slice board
git show refs/claims/ledger:PARTITIONS.md            # generated partition board
git show refs/claims/ledger:partitions/PT-0009.jsonl # one partition's event log
python3 -B scripts/slice_ledger.py check             # replay gate
```

The fetch rewrites your local copy with the remote's; that is a fetch into a
local ref, not a rewrite of the ledger's history. `slice_ledger.py check`
prints one line, `gate-report: claim-ledger OK` or `FAIL`, and exits 0, 1 or
3. A missing claim ref is `NOT_RUN` or a refusal, never an empty pass.

## The life of a partition

| State | Meaning | Reached by |
| --- | --- | --- |
| `proposed` | Open. It may be claimed when its slice is proposed, its package is active and no explicit `blocked_on` hold applies. `depends_on` is route metadata, not a claim gate | The start; also `release` or `reopen` |
| `claimed` | One session holds it on a dated `work/` branch | `checkout` |
| `in_review` | Work is submitted at an exact commit for independent review | `check-in` |
| `blocked` | A claim is stopped with a recorded reason that names the blocker | `block` |
| `accepted` | A reviewer who did not write the work accepted that exact commit | `accept` |

A partition may hold only one holder at a time. The writer submits and never
accepts. A reviewer must be a different session from the holder and from
anyone who worked inside the claim. A rejection returns the partition to
`claimed` and stays on the record with its reason. Releasing a claim needs a
reason; a claim is a 24-hour lease, not ownership. A claim can be released by
its holder at any time, and by another session after it has had no activity
for 24 hours. The lead may release another holder's claim before that
threshold only with `release --override --reason`, which records the override,
the reason and the releasing agent in the ledger; an override is not a device,
model or driver authorization. Active delegated work sessions still block
release. Delegated work inside a claim is recorded with the `session-` commands,
which never claim a partition and never accept work.

`depends_on` records route order for readers; it does not make one partition
wait for another. Claim eligibility ignores it, so independent work can run in
parallel. An unknown dependency is still a metadata finding, and an explicit
`blocked_on` hold still prevents a claim.

## What changed, and what was retired

Before this change, claim state was a branch named `slice-ledger`. It is now
the ref `refs/claims/ledger`, and the work unit is smaller and more exact.

| Before | Now |
| --- | --- |
| The claim log was the branch `slice-ledger` | The claim log is the ref `refs/claims/ledger`, which is not a branch |
| A slice (`SL-nnnn`) could be claimed, with a final "integration" claim to close it | Only a partition (`PT-nnnn`) can be claimed. A slice's state is derived |
| A clone fetched the ledger with the branches | Fetch the ref by name: `git fetch origin +refs/claims/ledger:refs/claims/ledger` |
| `scripts/claim-set.sh` claimed a slice | Removed. Use `scripts/collaboration.py checkout PT-nnnn` |
| The CI step and gate report were named `slice-ledger` | They are named `claim-ledger` |

A slice id given to a claim command is refused with exit 2 and a pointer to
the partition tool. The archived slice-level events stay readable, and the
replay gate and the derived slice state still read them, but no tool adds a
line to them.

The history of the retired branch was moved, unchanged, to the claim ref: the
first commits of the ref are the root and tip commits of the old branch, with
every commit in between. The branch was then deleted. The old root and tip
commits and a full index of its events are kept in
[docs/collaboration/claim-ledger-record.md](../docs/collaboration/claim-ledger-record.md).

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

## Completing a partition

1. Keep evidence, task scope, route and traceability changes together. Push
   work for review and verify the remote SHA. Submit the pushed commit and
   evidence paths from the claiming checkout. Blocked work needs a blocker,
   owner role and expiry. Heartbeat daily; release abandoned work with a reason.
   Never take over, release or edit another session's claim except through the
   24-hour stale rule or an audited lead override.
2. The independent reviewer checks the submitted revision and records the
   verdict; the post-commit audit owns evidence-backed task ticks. Do not
   accept with open partition tasks.
   The evidence and reviewer note land on `main` with the work. After fetching,
   the reviewer accepts with `--commit <submitted-full-sha>` at the exact revision
   submitted for review (never a moving branch), `--note` and their own `--agent` identity.
3. The claim ledger (`refs/claims/ledger`) stores events, not code. It is one
   ref, never a branch. Never merge, rewrite or manually edit it or its
   generated boards; each write appends a commit to the previous tip. The
   [old set index](changes/local-inference-2026/sets.md)
   and [claim files](claims/README.md) are frozen audit inputs, not queues.
   The same fetch-by-name rule applies before `check`: a stale local copy of
   the ref would replay old events.
   Refresh the tracking snapshot from fetched refs with
   `python3 -B scripts/slices-tracker.py > openspec/slices/tracking.md`.
4. Before pushing, run `python3 -B scripts/check-openspec-sync.py --repo .`
   for archival consistency, `python3 -B scripts/slice_ledger.py check` for
   live state, and the full local and AIGGP checks in `CLAUDE.md`.
   Missing inputs mean `NOT_RUN`, not success. Fix drift at its source.

## Roles

| Role | Responsibility |
| --- | --- |
| Writer | Produces the artifact and evidence for one partition; never ticks a box |
| Reviewer | Independent audit of a submitted commit; returns a verdict and findings; never ticks a box |
| Owner role | Named in the brief; accountable for the set's decision |
| Maintainer | Lands reviewed work, keeps the maps current, and protects the gate contract and the claim ledger |

The independent post-commit audit owns every task tick, after the commit lands.

## Questions

If a set's brief, spec or map disagree, stop and record the disagreement in
the set's `tasks.md` as an open gap with a named blocker. Do not resolve a
conflict by weakening a gate or by inventing a result.
