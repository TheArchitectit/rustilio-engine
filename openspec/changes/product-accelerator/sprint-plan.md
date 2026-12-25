# Sprint plan — product-accelerator

**State:** proposed P5 child of [local-inference-2026](../local-inference-2026/proposal.md); no sub-sprint started. **Queue:** [tasks.md](tasks.md). **Briefs:** [P5.1](sprints/01-device-qualification.md), [P5.2](sprints/02-accelerated-inference.md).
## Route

| Sub-sprint | Goal | Depends on | Exit gate | Brief |
| --- | --- | --- | --- | --- |
| P5.1a | Qualification cell on an approved stock host | P0, D-LI-05 | cell note: approval, identity, revision, commands; stock fixture PASS | [01](sprints/01-device-qualification.md) |
| P5.1b | Real-model stock-device qualification | P5.1a current PASS; P1.1; P1.2 CPU reference; P3.2a; P4.1 + calibration backend | calibration parity plus measured fit | [01](sprints/01-device-qualification.md) |
| P5.2a | Interchangeable backend, parity, transfer | P5.1b PASS; P4; P1.2 | off-device no-fallback, parity, transfer | [02](sprints/02-accelerated-inference.md) |
| P5.2b | Split plan and rollback | P5.2a; P4.2 | plan and rollback recorded; split NOT_RUN | [02](sprints/02-accelerated-inference.md) |

## Order

- Only the P5.1a stock fixture is independent after P0 and D-LI-05 (approved host, window, safety); a missing or nonpassing fixture always stops and no model step follows.
- P5.1b has no NOT_RUN shortcut: it requires a current same-cell P5.1a PASS, P1.1 verified artifact identity, a P1.2 CPU reference for that calibration graph, P3.2a admission, and a minimal packed device operator path (P4.1 plus the calibration backend brought up in P5.1b, not depending on P5.2). The second graph is not part of calibration; it qualifies in P5.2.
- P5.2 adds general backend coverage, transfer, split plan and the primary model and needs P5.1b PASS, P4 and P1.2. P4.2 needs the P3.2 resource contract; P3.1 measurements repeat on each qualified path when available.
- P6.1 consumes a P5 result only for an accelerator envelope or claim it actually needs; an unqualified P5 leaves a CPU-only P6 claim intact.
- The alternate driver H1 is an independent blocked hold: not required, no driver implementation, never a dependency of P5.1 or P5.2. GAP-DRV links are references only, not dependencies.
## Roles and gates

The writer executes one sub-sprint and writes the evidence; a separate independent reviewer re-reads artifacts and gates; only the lead commits. Tasks and evidence land in one diff; a red gate is a result, never retried into green; a rollback preserves the failure record and never rewrites a failure as NOT_RUN. A gate result is only PASS, FAIL or NOT_RUN; BLOCKED is workflow status and maps to NOT_RUN with a named blocker, owner and expiry (never invented). Negative paths are proven off-device, never on a device. Open decisions: D-ACC-1 approved host and window, D-ACC-2 primary pairing and second graph, D-ACC-3 whether multi-device is in the first P6 envelope.
