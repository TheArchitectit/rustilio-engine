# RUSTILIO agent handoff

RUSTILIO is building a GPU-only inference engine for open GGUF. CPU fixtures and an independent oracle are test tools, not a serving path or fallback. RAM and SSD are staging tiers. A green fixture is not a performance, quality or support claim.

## Find work before editing

Start from a fresh, full clone of `main`, one checkout per session. Read [CLAUDE.md](../CLAUDE.md), [SPRINTS](../openspec/SPRINTS.md), the [working agreement](../openspec/COLLABORATION.md) and the selected product change's sprint brief, `tasks.md` and `traceability.md`. Work only the named queue. Resolve disagreements in the owning capability, not a parallel package.

```sh
git fetch origin --tags
# Export NVDRIVER_SOURCE pointing at your own clean full canonical clone.
python3 -B scripts/check-nvdriver.py   # save the full run-start SHA outside the repo
collab() { python3 -B scripts/collaboration.py "$@"; }
collab status                         # JSON: holders, waiting_on, task_ids, sessions
python3 -B scripts/slice_status.py     # human boards
collab next                           # candidates, not reservations
```

At migration the ledger accepted P0.1a/b, P0.2a/b, P1.1, P3.1a and P3.2a. P4.1a (PT-0009, checked descriptors) was the next candidate. P1.2 still needed D-LI-02. Always use live `next`, not this snapshot. Check [task IDs](../openspec/slices/task-map.jsonl) and [parent acceptance rows](../openspec/slices/slice-scope.md). A blocker or an empty queue is not permission to invent work.

## Writer: branch, commit, push

Set `pt` to an offered PT ID and `agent` to a unique public session label. The claim names the branch `work/<UTC date>-<pt>-<claim handle>`; the name is generated, so two claims of one PT never share a branch. Read it back with `git branch --show-current`. Never put infrastructure or personal details in the ledger. Stop on any nonzero result; inspect status before retrying.

```sh
collab checkout "$pt" --agent "$agent"                # claims, then opens the dated work/ branch
collab status "$pt"
collab heartbeat "$pt" --agent "$agent"               # at least daily
# Stage only intended files, including evidence and the independent review note.
git commit -m "$summary" -m "Slice: $parent" -m 'Co-Authored-By: Claude Code <noreply@anthropic.com>'
```

Do not leave a commit only on disk. The lead runs the checks below, then `collab check-in "$pt" --agent "$agent" --evidence "$evidence"`. This pushes and verifies the work branch, then submits HEAD for independent review. It does **not** merge. For an unfinished checkpoint, run `branch=$(git branch --show-current)` and `git push origin "HEAD:refs/heads/$branch"`, then compare `git ls-remote origin "refs/heads/$branch"` to `git rev-parse HEAD`; record the branch, SHA and remaining work. If blocked, use `collab block "$pt" --agent "$agent" --reason "$blocker_owner_expiry"`. Never abandon a branch silently or delete unmerged work. To close a branch without landing it, release or finish its claim first, then run `bash scripts/retire-work.sh "$branch" "$full_sha" --abandon` and cite the SHA it prints in the release reason or audit record.

## Agents and subagents

The PT holder delegates disjoint `TK-` IDs, not a second PT claim. In a separate checkout use the holder's delegated `--claim` for mutations when the local handle is absent. Use the returned `WRK-` ID as `run`. The `agent-*` aliases also work.

```sh
collab session-checkout "$pt" --holder "$agent" --worker "$worker" --tasks "$tk"
collab session-checkpoint "$pt" --holder "$agent" --worker "$worker" --session "$run" --summary "$progress"
collab session-status "$pt"
collab session-check-in "$pt" --holder "$agent" --worker "$worker" --session "$run" --summary "$result" --evidence "$evidence" --push
```

Use a fresh `work/<YYYY-MM-DD>-<label>` branch for child commits. For a stopped session use `session-release` with holder, worker, session and `--reason`. Merge checked-in child commits into the PT branch without squashing. Close every session before PT check-in. Child check-in is neither PT submission nor acceptance. Retire child branches with `bash scripts/retire-work.sh <branch> <full-sha>` once their exact tips are on remote main.

## Checks and boundaries

An unclaimed gate-integrity gap is a blocking note: a row in the owning change's
`findings.md`, with owner, label, revision and resolution criteria, as
[`test-evidence-discipline`](../openspec/changes/test-evidence-discipline/findings.md)
does. The failure registry is for fixed defects, not open gaps.

Use your own Rustup, Cargo home and target directory. Install the untracked AIGGP framework at `.devgate` at the commit `CONTRIBUTING.md` pins; a newer checkout changes some gate results. Never add it as a submodule. Every build is wrapped, including ad hoc cargo commands. `check-local.sh` wraps its own build. From a clean committed tree:

```sh
python3 -B scripts/slice_partitions.py --registry-ref HEAD check
bash scripts/check-local.sh && DEVGATE_ROOT="$PWD/.devgate" python3 -B scripts/rebuild.py -- bash scripts/run-aiggp-gates.sh
python3 -B scripts/check-nvdriver.py --verify-only --expect "$start_sha"
```

Quote the full final PASS line at handoff, never pin the driver source in the repo. Record exact revision, commands, outcomes and remaining gaps: PASS, FAIL or NOT_RUN with blocker, owner and expiry. No retry-to-green. No model access, download, LLM execution, GPU, driver or runner action here. Device work requires separate approval, a recovery owner and window, watchdog, switched power and alerts, on the approved device host that owns exactly one GPU ([`GPU-HOSTS.md`](GPU-HOSTS.md); an earlier VFIO-guest draft is retired: no container, VM or passthrough guest is a run target). The alternate driver needs its own approval. P6.1 requires same-cell P5.2 qualification.

## Lead and independent reviewer: finish the branch

1. Review the exact submitted SHA and evidence. On rejection use `collab reject "$pt" --agent "$reviewer" --reason "$reason"`; correct and resubmit. A review note and all evidence paths must exist **at the submitted SHA**. Do not squash or rebase away worker commits.
2. After review and checks, the lead runs `bash scripts/finish-work.sh "$branch" "$submitted_sha"` in the writer checkout. It fast-forwards remote `main`, verifies ancestry, then retires that exact remote and local branch. If `main` diverged, retain work, merge current `origin/main` into the work branch, rerun checks and resubmit for review. Never force-push. For a [cadence release](RELEASING.md), push main and the new immutable tag atomically first, then use the helper for cleanup. No GitHub Release object without approval.
3. Only an independent reviewer who did not participate accepts: `collab accept "$pt" --agent "$reviewer" --commit "$submitted_sha" --note "$note"`. Use the submitted SHA, not a later main tip. A slice is never claimed: once every one of its partitions is accepted (or its registry baseline says accepted), its state reads accepted on the next board; there is no integration claim and no slice-level check-in.
4. One independent post-land auditor owns all evidence-backed task ticks and checks derived records. The writer never self-accepts. Report the verified main SHA, the claim-ledger tip (`git rev-parse refs/claims/ledger`), cleanup result and any unresolved work. The claim ledger is the append-only ref `refs/claims/ledger`: never merge, rewrite or delete it, and never edit its generated boards by hand.

## Errata (2026-12-28)

Recorded here because commit messages and generated headers are not rewritten.

- Commit `12929c09a825f980105a70dff147a1630e17018b` says a future-model queue joined the portfolio, the candidate register and the goal slices in that commit. Its diff does not contain that queue; the queue arrived in later commits.
- Commit `af8cea2a0501b42dfdc7514d5f3e9a77d5d81fb8` carries no trailer.
- The `CHECKSUMS.sha256` header names `python3 scripts/gen-checksums.py verify`. The generator is untracked and lives at `.devgate/scripts/gen-checksums.py`; use `python3 -B .devgate/scripts/gen-checksums.py verify --repo .`.

