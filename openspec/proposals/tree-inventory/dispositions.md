# Disposition ledger review

**Queue items:** 9, 12 and 13 (see `openspec/AUTOMATED-RUN-QUEUE.md`).
**Scope:** `.guardrails/spec-dispositions.json` and the traceability gate.
**Gate:** `python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions`
→ **62/67 covered, 5 dispositioned, 0 unhandled**, exit 0. This is a local,
DevGate-only measurement; a clean clone of this main-based branch cannot run it.

## Current shape

- **5 rows**, all `NOT_RUN`:
  - `drv-lane-01`, `drv-lane-03`, `drv-lane-05` — no provisioned lane/run;
  - `strata-parity-baseline-01`, `-02` — parity-ledger/record requirements with
    no executable test in this branch.
- **62 requirements are covered** by a named test marker (55 placements over 53
  IDs, plus the 9 pre-existing `drv-sel-*`/`drv-lane-*` markers).
- **Every row has an owner and reason.** The tool enforces both.
- **Expiry is unset** on all rows: `unset (D-4)` / `unset (D-5)` for the lane
  rows, `unset (owner decision)` for the parity rows.

## Findings

1. **Owner and reason: pass.**
2. **Expiry: still open.** No row has a real date; the tool ignores `expiry`.
   D-4 and an owner decision for the parity set must set them.
3. **Owners are role placeholders.** D-4 should name one accountable owner.
4. **The parity rows are correctly unbound.** They describe a ledger and a proof
   policy, not behavior; do not attach a test marker to make the count look
   better.
5. **A marker on a `NOT_RUN` row is rejected** by the gate. If a bound ID later
   loses its marker, move it back to `NOT_RUN` in the same push.

## Recommendation

- At D-4, set a real owner and expiry across the five rows.
- Keep traceability advisory until the two parity rows have a recorded run or a
  reviewed disposition; do not enable blocking on `strata-parity-baseline`.
- Re-run this review after any ledger change; the gate is the source of truth.

## Non-claims

This review proves the ledger is complete for 67 requirements: 62 bound, 5
dispositioned. It does not prove behavior for the bound requirements (a marker
is a binding, not a result) and it does not make any `NOT_RUN` row green.
