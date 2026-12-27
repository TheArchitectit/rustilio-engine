# Traceability — product evidence (P0)

**State:** P0.1a and P0.2a independently audited PASS for the historical scope in [tasks](tasks.md) only; stronger requirements remain open under 2.5; P0.1b and P0.2b remain open. This table names the exact requirement headings in the two specs and the artifact that satisfies or will satisfy each. A planned artifact is not evidence until the independent reviewer records it.

| Exact requirement | Sprint | Tasks | Evidence or planned test | Open gap |
| --- | --- | --- | --- | --- |
| `Baseline ledger pins the immutable evidence tree and separates reference provenance from snapshots` | P0.1a | 1.1–1.2 | [ledger](ledger.md), [audit](reviews/2026-12-27-p01a.md) | 2.5: verify controlled classes and path hygiene; docs-only successor is not baseline |
| `Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results` | P0.1b | 1.3–1.4 | manifest rows, contract rows with `declared_at` and minimum sample count, rejection list | verify [decisions](decisions.md) and [contracts](workload-contracts.md) independently; headers do not prove completeness, fit, pairing or usable context |
| `Every gate is PASS, FAIL or NOT_RUN with scoped ownership and captured evidence` | P0.2a | 2.1–2.2 | [gate schema and negative cases](gate-contract.md), [audit](reviews/2026-12-27-p02a.md); 2.5: verify scoped ownership and both PASS shapes | no gate record populated; all P0 gates are `NOT_RUN` |
| `Gate evidence is reproducible at the handed-off head and never weakened` | P0.2a and P0.2b | 2.2–2.3 | [head, command and environment binding](gate-contract.md); gate inventory pending | no executed head or command; the stale-head case is untested |
| `Safety and support-claim bounds are recorded before execution` | P0.2b | 2.4 | safety record and claim matrix | LLMs off; no device, driver or model evidence; future approval absent |
| `A gate result rests on real behavior, never on a double` | P0.2a and P0.2b | 2.1–2.4 | negative-evidence boundary; rejected success-claim cases | no double inventory exists yet; all doubles must be removed or restricted to negative proof |
| `The definition of done counts tracked gate inputs only` | P0.2b | 2.2–2.4 | tracked gate inventory; optional local-extras table | `.devgate/` overlay runs are optional and not audited here |
| `Every ledger reference carries one evidence class` | P0.1a / P0.2b | 1.1, 2.5 | [ledger](ledger.md) | verify exactly one controlled class per row |
| `The ledger cites repo-relative paths only` | P0.1a / P0.2b | 1.1, 2.5 | [ledger](ledger.md) | repeat privacy review |
| `Workload contracts declare their targets and sample count before results` | P0.1b | 1.4 | [contracts](workload-contracts.md) | independent chronology check |
| `A single sample or a bare header is not performance evidence` | P0.1b | 1.3–1.4 | [manifest](portfolio-manifest.md) | inspect coverage and smoke labels |
| `A NOT_RUN row is blocked or placeholder and never a pass` | P0.2b | 2.3, 2.5 | gate inventory | verify named blockers and expiry |
| `A PASS records the evidence its gate type produces` | P0.2b | 2.5 | reviewed records | verify command vs attestation |
| `A FAIL retains its evidence and a written diagnosis` | P0.2b | 2.5 | original output and findings | verify retention |
| `A support claim names the exact tested cell` | P0.2b | 2.4 | support matrix | no support inferred from metadata |

**Focus coverage:** portfolio manifest and contracts (requirement 2, tasks 1.3–1.4), targets before results (task 1.4), provenance and pin (requirement 1, tasks 1.1–1.2), tri-state gates (requirements 1–2, tasks 2.1–2.3), safety (requirement 3, task 2.4), double boundary and tracked-input done (requirements 4–5, tasks 2.1–2.4).

## Open gaps

- P0.1b: [manifest](portfolio-manifest.md) and [freeze](corpora/c-cal-1/freeze.json) are working evidence, not acceptance. See the [historical audit](../../../docs/review-2026/audit/p01b-2026-12-27.md). Re-review the fixes; do not transfer the verdict to a newer head.
- The [WC-03 reference execution](decisions.md#7-owner-record-the-wc-03-execution-scope-audit-finding-f1-2026-12-27) is not an engine benchmark, device qualification or permission to run another measurement.
- P0.2b: tasks 2.3–2.5 must reconcile the inventory and all new scenarios, including negative-only doubles and tracked inputs, before P0 exits.
