> Historical only: `2f48f3c70173b3ce40216c83735c348e43f1dfe4` (`openspec/proposals/tree-inventory/verification.md`). Not current evidence, instructions or authorization.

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

## After application and binding (2026-12-24)

The map was applied (D-1) and 53 IDs were bound to named tests (55 placements,
`test-bindings.md`). Re-checked:

| Check | Result |
| --- | --- |
| Requirement IDs in the tree | 67 |
| Requirements | 67 |
| Disposition rows | 5 |
| Marker-covered | 62 |
| Unhandled | 0 |
| Test placements bound | 55 (53 unique IDs) |
| `openspec validate --all --strict` | 40/40 |

The inventory checks above still hold. The two `strata-parity-baseline`
requirements remain `NOT_RUN`: they are record/policy requirements with no
executable test in this branch.

## What this does not prove

- An applied ID is a name, not a binding. Nothing here demonstrates behavior.
- The 55 adopted requirements remain unbound; their `NOT_RUN` rows say so.
- No hardware ran.
