# Traceability — product evidence (P0)

**State:** P0.1a and P0.2a independently audited PASS for the historical scope in
[tasks](tasks.md) only; P0.1b and P0.2b remain open pending the independent
re-review and audit. This table names the exact requirement headings in the
specs and the artifact that satisfies or will satisfy each. A planned artifact
is not evidence until the independent reviewer records it; no task box is ticked
by this table.

| Exact requirement | Sprint | Tasks | Evidence or planned test | Open gap |
| --- | --- | --- | --- | --- |
| `Baseline ledger pins the immutable evidence tree and separates reference provenance from snapshots` | P0.1a | 1.1–1.2 | [ledger](ledger.md), [audit](reviews/2026-12-27-p01a.md) | 2.5: verify the controlled class and path hygiene; the docs-only successor is not a baseline |
| `Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results` | P0.1b | 1.3–1.4 | [manifest](portfolio-manifest.md), [contracts](workload-contracts.md), [freeze](corpora/c-cal-1/freeze.json), [owner record](decisions.md) | independent re-review at a handed-off head; headers do not prove completeness, fit, pairing or usable context |
| `Every gate is PASS, FAIL or NOT_RUN with scoped ownership and captured evidence` | P0.2a and P0.2b | 2.1–2.3 | [schema](gate-contract.md) Sec. 1, [registry](gate-registry.md) Sec. 2; [audit](reviews/2026-12-27-p02a.md) | every inventory row is `NOT_RUN`; the P0.2b audit is not yet recorded |
| `A NOT_RUN row is blocked or placeholder and never a pass` | P0.2b | 2.3, 2.5 | [registry](gate-registry.md) Sec. 2: named blocker on every row, role owner, and the architect-input placeholder for every unsupplied expiry | the placeholder expiry is unresolved by the architect; no exit-head gate record exists |
| `Gate evidence is reproducible at the handed-off head and never weakened` | P0.2a and P0.2b | 2.2–2.3, 1.2.2 | [schema](gate-contract.md) Sec. 2, [matching policy](gate-registry.md) Sec. 4, [matching output](evidence/p02b/gate-matching.txt) | no product gate ran at an exit head; the matching proof is offline, not a parity result |
| `A PASS records the evidence its gate type produces` | P0.2b | 2.5 | [gate contract](gate-contract.md) Sec. 1.1: captured command output for a runtime gate, a reviewer attestation naming session, head and artifacts for a documentation-review gate; the two shapes are applied in [registry](gate-registry.md) Sec. 3 | no P0 gate `PASS` exists; the P0.2b attestation is pending |
| `A FAIL retains its evidence and a written diagnosis` | P0.2b | 2.5 | [registry](gate-registry.md) Sec. 3 keeps the two tracked suite `FAIL`s visible with their diagnosis | `completion-audit` and `openspec-proof` remain open and are never retried into green |
| `Safety and support-claim bounds are recorded before execution` | P0.2b | 2.4 | [safety envelope](safety-envelope.md), [support matrix](support-claim-matrix.md), [decisions](decisions.md) Sec. 8 | no window, checklist sign-off or execution authorization exists |
| `A support claim names the exact tested cell` | P0.2b | 2.4 | [support matrix](support-claim-matrix.md) Sec. 2: concrete metadata, upstream, snapshot, prototype, unexecuted and measured rows | zero support claims admitted; no measured same-cell `PASS` exists |
| `A gate result rests on real behavior, never on a double` | P0.2a and P0.2b | 2.1–2.4 | [support matrix](support-claim-matrix.md) Sec. 3: doubles are negative evidence only | the tree-wide double inventory and O-REV-8 rework are not audited here |
| `The definition of done counts tracked gate inputs only` | P0.2b | 2.3–2.5 | [registry](gate-registry.md) Sec. 7: tracked inputs only; the `.devgate/` overlay is an optional local extra and cannot upgrade a row | no exit-head run; the overlay is untracked and not audited here |
| `Every ledger reference carries one evidence class` | P0.1a / P0.2b | 1.1, 2.5 | [ledger](ledger.md) and [manifest](portfolio-manifest.md) classes | verify exactly one controlled class per row in the exit review |
| `The ledger cites repo-relative paths only` | P0.1a / P0.2b | 1.1, 2.5 | [ledger](ledger.md), [decisions](decisions.md) Sec. 8 | repeat the privacy review at the landed head |
| `Workload contracts declare their targets and sample count before results` | P0.1b | 1.4 | [contracts](workload-contracts.md) with `declared_at`, targets and sample floor | independent chronology check; the numeric floor stays `BLOCKED: architect input` |
| `A single sample or a bare header is not performance evidence` | P0.1b | 1.3–1.4 | [manifest](portfolio-manifest.md), [contracts](workload-contracts.md) smoke labels | inspect coverage and smoke labels in the re-review |

**Scenario coverage.** Every scenario in
[specs/gate-integrity/spec.md](specs/gate-integrity/spec.md) maps to a task and
an evidence row above: scoped ownership and invented-owner rejection (2.3/Sec. 2),
blocked or placeholder `NOT_RUN` (2.3/Sec. 2), pass-or-fail evidence shapes
(2.5/Sec. 3–Sec. 4), reproducible head and no-weakening (1.2.2/Sec. 4 and 2.3/Sec. 4), safety
and no negative device test (2.4/[safety](safety-envelope.md)), exact tested
cell (2.4/[claims](support-claim-matrix.md)), real behavior not a double
(2.4/Sec. 3), and tracked-input done with the optional overlay
(2.3–2.5/[registry](gate-registry.md) Sec. 7).

## Open gaps

- P0.1b: [manifest](portfolio-manifest.md) and [freeze](corpora/c-cal-1/freeze.json) are working evidence, not acceptance. See the [historical audit](../../../docs/review-2026/audit/p01b-2026-12-27.md). Re-review the fixes; do not transfer the verdict to a newer head.
- The [WC-03 reference execution](decisions.md#7-owner-record-the-wc-03-execution-scope-audit-finding-f1-2026-12-27) is not an engine benchmark, device qualification or permission to run another measurement.
- P0.2b: the inventory, safety envelope and support matrix are written but not independently audited; every gate row is `NOT_RUN`; no owner-supplied expiry exists beyond the architect-input placeholder.
