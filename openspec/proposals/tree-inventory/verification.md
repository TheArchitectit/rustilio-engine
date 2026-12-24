# Inventory verification — live tree

**Queue item:** 11 (see `openspec/AUTOMATED-RUN-QUEUE.md`).
**Method:** a fresh parse of `openspec/changes/*/specs/*/spec.md`, compared
against the committed inventory documents and `id-map.md`. Read-only.

## Result: PASS

| Check | Expected | Observed |
| --- | --- | --- |
| Capabilities in the tree | 41 | 41 |
| Requirements in the tree | 67 | 67 |
| Existing IDs (`alternate-driver-support`) | 12 | 12 |
| Rows in `id-map.md` | 67 | 67 |
| Duplicate proposed IDs | 0 | 0 |
| Proposed IDs outside `[A-Za-z0-9-]+` | 0 | 0 |
| IDs outside `alternate-driver-support` | 0 | 0 |
| `inkling2.md` requirements (doc vs tree) | 31 vs 31 | match |
| `qwen36.md` requirements (doc vs tree) | 17 vs 17 | match |
| `misc.md` requirements (doc vs tree) | 7 vs 7 | match |
| Per-(change, capability) count mismatches | 0 | 0 |

## What this proves

- Every requirement heading in the tree appears exactly once in `id-map.md`.
- No proposed ID collides with another, and every proposed ID matches the
  supported shape.
- The three inventory documents' summaries match the live tree.
- No requirement ID was added outside the active `alternate-driver-support`
  change.

## What this does not prove

- A proposed ID is a name, not a binding. Nothing here demonstrates behavior.
- The inventory was not applied: no `<!-- id: -->` marker, `// spec:` binding,
  or disposition-ledger row was added.
- No hardware ran.
