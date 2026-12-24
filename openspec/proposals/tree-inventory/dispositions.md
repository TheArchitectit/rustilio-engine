# Disposition ledger review

**Queue items:** 9 and 12 (see `openspec/AUTOMATED-RUN-QUEUE.md`).
**Scope:** `.guardrails/spec-dispositions.json` and the traceability gate.
**Gate:** `python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions`
→ **9/67 covered, 58 dispositioned, 0 unhandled**, exit 0. This is a local,
DevGate-only measurement; a clean clone of this main-based branch cannot run it.

## Current shape

- **58 rows.** Three pre-existing lane rows plus the 55 IDs adopted under D-1.
- **Every row is `NOT_RUN`** with a non-empty owner and reason. The tool enforces
  both.
- **Expiry:** the three lane rows carry `unset (D-4)` / `unset (D-5)`; the 55
  adopted rows carry `unset (owner decision)`. The tool does not validate
  `expiry`, so this is a process gap, not a gate failure.
- **9 requirements are marker-covered** and therefore have no row:
  `drv-sel-01..06`, `drv-lane-02`, `-04`, `-06`.
- **0 requirements are unhandled.**

## Findings

1. **Owner and reason: pass.** Every `NOT_RUN` row has both.
2. **Expiry: still open.** No row has a real date. Do not invent one; D-4 and an
   owner decision for the adopted set must set them.
3. **Owners are role placeholders** (`rustilio maintainers (D-1 applied)`).
   D-4 should name one accountable owner.
4. **All 55 adopted rows are unbound.** That is correct at adoption: no source
   marker exists for them. Bind a row only to a named test; otherwise leave it
   `NOT_RUN`.
5. **Marker-covered rows must not stay `NOT_RUN`.** The tool rejects that state.
   Remove or re-state a row when its ID becomes covered.

## Recommendation

- At D-4, set a real owner and expiry across the ledger, starting with the three
  lane rows.
- Do not enable `gate-config` blocking for any capability before its uncovered
  set is dispositioned with an owner and expiry.
- Re-run this review after any ledger change; the gate is the source of truth,
  not this table.

## Non-claims

This review proves the ledger is well-formed and complete for the 67
requirements. It does not prove any behavior, and it does not make a `NOT_RUN`
row green.
