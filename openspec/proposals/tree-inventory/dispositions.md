# Disposition ledger review

**Queue items:** 9, 12, 13 and 14 (see `openspec/AUTOMATED-RUN-QUEUE.md`).
**Scope:** `.guardrails/spec-dispositions.json` and the traceability gate.
**Gate:** `python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions`
→ **62/67 covered, 5 dispositioned, 0 unhandled**, exit 0. This is a local,
DevGate-only measurement; a clean clone of this main-based branch cannot run it.

## Current rows

| ID | State | Owner | Reason | Expiry |
| --- | --- | --- | --- | --- |
| `drv-lane-01` | `NOT_RUN` | TheArchitectit (repository owner) | Lane contract designed; no pre-provisioned `gpu-nvdriver` host, so the preflight has never executed. | 2027-03-31 |
| `drv-lane-03` | `NOT_RUN` | TheArchitectit (repository owner) | No lane run has produced an evidence record; the runbook defines the fields. | 2027-03-31 |
| `drv-lane-05` | `NOT_RUN` | TheArchitectit (repository owner) | Promotion to blocking needs the first green run; none exists. | 2027-03-31 |
| `strata-parity-baseline-01` | `NOT_RUN` | TheArchitectit (repository owner) | Parity ledger/record requirement; no executable test in this branch. | 2027-03-31 |
| `strata-parity-baseline-02` | `NOT_RUN` | TheArchitectit (repository owner) | Parity ledger/record requirement; no executable test in this branch. | 2027-03-31 |

## Findings

1. **Owner and reason: pass.** Every row has both.
2. **Owner: named.** D-4 was recorded on 2026-12-24; the accountable owner is the
   repository owner, not a role placeholder.
3. **Expiry: set.** All five rows expire **2027-03-31**. Re-review at that date
   or earlier if the lane or parity evidence lands.
4. **The two parity rows are correctly unbound.** They describe a ledger and a
   proof policy, not behavior; do not attach a test marker to improve the count.
5. **A marker on a `NOT_RUN` row is rejected** by the gate. If a bound ID later
   loses its marker, move it back to `NOT_RUN` in the same push.

## Recommendation

- Re-review the five rows by 2027-03-31; the lane rows need a provisioned run,
  the parity rows need a recorded parity run or a reviewed decision.
- Keep traceability advisory for these five; do not enable blocking on
  `strata-parity-baseline` before its evidence exists.
- Re-run this review after any ledger change; the gate is the source of truth.

## Non-claims

This review proves the ledger is complete for 67 requirements: 62 bound, 5
dispositioned with owner and expiry. It does not prove behavior for the bound
requirements and it does not make any `NOT_RUN` row green.
