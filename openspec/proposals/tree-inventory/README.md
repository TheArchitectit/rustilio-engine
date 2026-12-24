# Tree inventory and proposals — index

**Queue:** items 1–13 of `openspec/AUTOMATED-RUN-QUEUE.md`, executed 2026-12-24 on
`work/openspec-automated-run`.
**Status:** **applied and bound 2026-12-24.** The 55 proposed IDs are in the
tree; 53 are bound to named tests (55 placements) and 2 parity-ledger
requirements remain `NOT_RUN`. `openspec validate` is 40/40 and traceability is
**62/67 covered, 5 dispositioned, 0 unhandled**. See
[`test-bindings.md`](test-bindings.md) and [`verification.md`](verification.md).

## Index

| File | Contents | Counts |
| --- | --- | --- |
| [`inkling2.md`](inkling2.md) | `inkling2-*` packages | 22 capabilities, 31 requirements, 56 scenarios |
| [`qwen36.md`](qwen36.md) | `qwen36-*` packages | 14 capabilities, 17 requirements, 36 scenarios |
| [`misc.md`](misc.md) | session, SmolLM2 and parity packages | 3 capabilities, 7 requirements, 13 scenarios |
| [`id-map.md`](id-map.md) | Whole-tree proposed ID/disposition map | 67 requirements; 12 existing; 55 proposed; 0 duplicates |
| [`dispositions.md`](dispositions.md) | Ledger review and D-4 expiry gap | 3 rows; 0 unhandled |
| [`verification.md`](verification.md) | Live-tree verification of the inventory and ID map | PASS: 41/67; 0 duplicates or mismatches |
| [`test-bindings.md`](test-bindings.md) | Which test each adopted ID is bound to | 53 bound / 2 unbound |

The inventories cover the 39 non-alternate capabilities: **55 requirements,
105 scenarios, 0 IDs**. The active `alternate-driver-support` change is
separate: 2 capabilities, 12 requirements, 9 marker-covered and 3 `NOT_RUN`
dispositions.

## What this is

- A read-only inventory of every requirement in the OpenSpec tree.
- A deterministic ID proposal: one change-slug prefix plus a two-digit index.
- A disposition proposal: every unmarked requirement is `NOT_RUN` with owner
  `unassigned (D-1)` and no expiry, pending an owner decision.
- Runnable, hardware-free preparation for the blocked sprints:
  `scripts/check-openspec-branch.sh`, `scripts/nvdriver/sprint02-baseline.sh`,
  `scripts/nvdriver/sprint03-evidence.sh`, and
  `ops/ci/nvdriver-lane/evidence-template.md`.

## What this is not

- Not spec adoption. Applying the ID map is decision **D-1** and needs an owner
  to review each binding and disposition.
- Not evidence. A proposed ID names a requirement; it does not demonstrate it.
- Not a hardware claim. Sprints 02–06 remain blocked on approved hardware, a
  dedicated GPU host/VM, or owner decisions D-4/D-5.

## Next owner decisions

1. **D-1:** **applied and bound** (ID scheme adopted 2026-12-24; 53 IDs bound,
   2 parity requirements still `NOT_RUN`).
2. **D-4:** **applied** (2026-12-24) — owner `TheArchitectit (repository
   owner)` and expiry `2027-03-31` on all five `NOT_RUN` rows.
3. **D-5:** promote the nvdriver lane only after Sprint 05's three green runs.

## Run logs

`docs/qa/automated-runs/2026-12-24T*-item-*.md` records each queue item: output,
gate exits, `NOT_RUN` blockers, and the commit subject.
