# Gate-coherence finding — two gates read the local task number

- **Raised:** 2027-01-01, after `41a0a18f` renumbered the served-row tasks
  (`openspec/changes/minicpm5-packed-moe/tasks.md` Sec. 4) from `18.1–18.3` to
  `4.1–4.3`.
- **State:** decided; one side authoritatively owns the fact (below).
- **Not a review verdict:** this record is a finding, not an approval.

## The fact both gates read

`tasks.md` Sec. 4 is section 4 of the change, so the pinned validator wants `4.x`.
The slices tracker (`scripts/partition-scopes.py` fed by
`openspec/slices/slice-scope.md`) keeps the group prefix `18.x` for the same
three tasks in SL-0049 — `18.1`, `18.2`, `18.3` are ledger keys there. One
string, two readers, two expected spellings.

## Measured, same tree, both spellings

| `tasks.md` spelling | `openspec validate --strict minicpm5-packed-moe` | `tests/test_slices_tracker.py` |
| --- | --- | --- |
| `4.1–4.3` (kept) | exit 0 | 12 passed, 53 subtests passed |
| `18.1–18.3` (reverted) | exit 1 (`Task "18.2" is under group 4`) | 12 passed, 53 subtests passed |

Commands: `openspec validate --strict minicpm5-packed-moe`;
`python3 -m pytest tests/test_slices_tracker.py -q`. The second row was measured
by rewriting only the three numbers in `tasks.md` and reverting with
`git checkout --`.

So yes: the gates can disagree about this fact, and they did. Before the fix
they disagreed and the tracker won by accident — it refused any spelling other
than the slice-scope key, which is why the change could not validate and track
at once.

## Which side is authoritative

- **The local spelling belongs to the pinned validator.** `openspec validate
  --strict` is the gate a change must pass, and its rule names the change's own
  section heading. `4.x` is the correct spelling and stays.
- **The tracker's authority is identity, not spelling.** Its `18.x` is the
  slice-scope group prefix and the ledger key for TK-0198..TK-0200. Renumbering
  the ledger would be a scope change, not a typo fix, and is out of scope here.

## What the fix does, and the cost it accepts

`scripts/partition-scopes.py` gained the anchored-spelling entry the groups
21–25 already use, so group 49 is located by its tasks' leading words and an
optional change-local number is stripped before matching. Ledger output is
byte-identical: TK-0198..TK-0200, tasks `18.1–18.3`, section `P5.2g`, text and
digests unchanged.

The accepted cost, stated plainly: for group 49 the tracker no longer reads the
local number at all, so a future renumbering of `tasks.md` Sec. 4 is invisible to
the tracker. It is not invisible overall — the pinned validator still rejects a
number that disagrees with its section heading, which is exactly how `41a0a18f`
was caught. The tracker keeps catching moved *identities* (added, dropped or
renumbered ledger keys) through its own guards.

## Provenance

nvdriver source verified at run start and before this record:
`PASS nvdriver master 9293e0db2f43fd96bf37711377c48948754048ff matches expected 9293e0db2f43fd96bf37711377c48948754048ff`.
Earlier citations are history at their own SHA.
