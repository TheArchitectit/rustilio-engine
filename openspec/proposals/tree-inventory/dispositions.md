# Disposition ledger review

**Queue item:** 9 (see `openspec/AUTOMATED-RUN-QUEUE.md`).
**Scope:** `.guardrails/spec-dispositions.json` and the traceability gate.
**Gate:** `python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions`
→ **9/12 covered, 3 dispositioned, 0 unhandled**, exit 0. This is a local,
DevGate-only measurement; a clean clone of this main-based branch cannot run it.

## Current rows

| ID | State | Owner | Reason | Expiry |
| --- | --- | --- | --- | --- |
| `drv-lane-01` | `NOT_RUN` | rustilio maintainers (D-4) | Lane contract designed; no pre-provisioned `gpu-nvdriver` host, so the preflight has never executed. | **unset** |
| `drv-lane-03` | `NOT_RUN` | rustilio maintainers (D-4) | No lane run has produced an evidence record; the runbook defines the fields. | **unset** |
| `drv-lane-05` | `NOT_RUN` | rustilio maintainers (D-5) | Promotion to blocking needs the first green run; none exists. | **unset** |

## Findings

1. **Owner and reason: pass.** Every `NOT_RUN` row has a non-empty owner and a
   non-empty reason. The gate enforces both.
2. **Expiry: not met.** No row carries an expiry. The tool does not validate an
   `expiry` field, so this is a process gap, not a gate failure. Do not invent a
   date; decision D-4 must name the owner and the expiry.
3. **Owner is a role, not a person.** `rustilio maintainers (D-4)` is a
   placeholder. D-4 should name one accountable owner.
4. **Applying the ID map would multiply the ledger.** `id-map.md` proposes 55
   new `NOT_RUN` rows. Each would need an owner and expiry. Do not apply that
   map before decision D-1 and an owner for the uncovered set.
5. **Marker-covered rows must not stay `NOT_RUN`.** The tool rejects a
   `NOT_RUN` row whose ID has a source marker. When a lane requirement becomes
   covered, remove or re-state its row in the same push.

## Recommendation

- At D-4, add `"expiry": "<date>"` to all three rows and replace the role owner
  with a named owner. Keep the state `NOT_RUN` until the corresponding run
  exists.
- Do not enable `gate-config` blocking for `nvdriver-ci-lane` before Sprint 05's
  three green runs; `openspec/gate-config.json` is advisory today.
- Re-run this review after any ledger change; the gate is the source of truth,
  not this table.

## Non-claims

This review proves the ledger is well-formed and complete for the current 12
requirements. It does not prove any lane behavior, and it does not make the
three `NOT_RUN` rows green.
