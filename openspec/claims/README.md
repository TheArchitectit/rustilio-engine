# Work-set claims

Frozen. Live state is on the slice-ledger branch.

One JSON file per claim. The file name is `<SET-ID>.<claim-id>.json`. Claims are
append-only records so several agents can work at once without colliding: never
edit a claim file that is not yours.

## Fields

| Field | Meaning |
| --- | --- |
| `set` | The set id from [`../changes/local-inference-2026/sets.md`](../changes/local-inference-2026/sets.md) |
| `claim_id` | `<SET-ID>-<UTC timestamp>`; unique per claim |
| `agent` | The session or agent id doing the work |
| `operator` | The human who started the agent |
| `branch` | The work branch, `work/<slug>` |
| `base` | The branch the work branch is cut from |
| `started_at` | UTC ISO timestamp |
| `status` | `claimed`, `in_progress`, `blocked`, `review`, `complete` or `abandoned` |
| `blocker` | Named blocker with owner role when `status` is `blocked` |
| `reviewer` | The independent reviewer's session or agent id |
| `reviewer_note` | Path to the reviewer note under the change's `reviews/` |
| `evidence` | Paths to the artifacts that carry the evidence |
| `notes` | Free-form, no secrets and no infrastructure names |

## Status transitions

`claimed` → `in_progress` → `review` → `complete`. A blocked claim moves to
`blocked` with a named blocker and returns to `in_progress` when the blocker is
cleared. `abandoned` means the set is free again; keep the record.

## Tracking several at once

```bash
python3 scripts/claims-status.py
```

prints every claim with its branch, status and the matching `sets.md` state.

## Claiming a set

```bash
bash scripts/claim-set.sh P0.1b --agent <session-id> --operator <login>
```

The script refuses a set that is already claimed and creates the work branch.
Commit and push the claim record before any other change so the other agents
can see it.
