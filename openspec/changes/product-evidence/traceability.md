# Traceability — product evidence (P0)

**State:** P0.1a and P0.2a complete and independently audited PASS; P0.1b and P0.2b remain open. This table names the exact requirement headings in the two specs and the artifact that satisfies or will satisfy each. A planned artifact is not evidence until the independent reviewer records it.

| Exact requirement | Sprint | Tasks | Evidence or test (planned) | Open gap |
| --- | --- | --- | --- | --- |
| `Baseline ledger pins 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 and separates reference provenance from snapshots` | P0.1a | 1.1–1.2 | [ledger pin, reference table and snapshot index](ledger.md); [independent review](reviews/2026-12-27-p01a.md) | docs-only successor and snapshots are evidence, not baseline; snapshot ref labels remain historical |
| `Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results` | P0.1b | 1.3–1.4 | manifest rows, contract rows with `declared_at`, rejection list | no numeric targets; headers do not prove completeness, fit, pairing or usable context |
| `Every gate is PASS, FAIL or NOT_RUN with a named blocker and evidence` | P0.2a | 2.1–2.2 | [gate contract and 19-case validation matrix](gate-contract.md); [independent review](reviews/2026-12-27-p02a.md) | no gate record populated; all P0 gates stay `NOT_RUN` until P0.2b |
| `Gate evidence is reproducible at the handed-off head and never weakened` | P0.2a and P0.2b | 2.2–2.3 | [binding and no-weakening rules](gate-contract.md) and [independent review](reviews/2026-12-27-p02a.md); P0.2b gate inventory planned | no executed head or command yet; live inventory populated in P0.2b |
| `Safety and support-claim bounds are recorded before execution` | P0.2b | 2.4 | [safety bounds and support-claim template](gate-contract.md) (P0.2a); P0.2b populated safety record and claim matrix planned | LLMs off; no device, driver or model evidence; future approval absent |

**Focus coverage:** portfolio manifest and contracts (requirement 2, tasks 1.3–1.4), targets before results (task 1.4), provenance and pin (requirement 1, tasks 1.1–1.2), tri-state gates (requirements 3–4, tasks 2.1–2.3), safety (requirement 5, task 2.4).

## Open gaps

- No whole-file SHA verification or identity test exists; the manifest is header-coverage only.
- No model, hardware, device or driver run exists in P0. Qwen3.6 35B is absent and not required; the 27B asset is distinct; the DeepSeek 2/5 set is rejected; Flash-Next is beyond memory.
- No quality or performance result exists, targets are not yet numeric, no implementation or support claim is made, and the independent audit has not been performed here.
