# Traceability — product evidence (P0)

**State:** P0.1a complete and independently audited PASS; P0.1b and P0.2 remain open. This table names the exact requirement headings in the two specs and the artifact that satisfies or will satisfy each. A planned artifact is not evidence until the independent reviewer records it.

| Exact requirement | Sprint | Tasks | Evidence or test (planned) | Open gap |
| --- | --- | --- | --- | --- |
| `Baseline ledger pins 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5 and separates reference provenance from snapshots` | P0.1a | 1.1–1.2 | [ledger pin, reference table and snapshot index](ledger.md); [independent review](reviews/2026-12-27-p01a.md) | docs-only successor and snapshots are evidence, not baseline; snapshot ref labels remain historical |
| `Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results` | P0.1b | 1.3–1.4 | manifest rows, contract rows with `declared_at`, rejection list | no numeric targets; headers do not prove completeness, fit, pairing or usable context |
| `Every gate is PASS, FAIL or NOT_RUN with a named blocker and evidence` | P0.2a | 2.1–2.2 | gate schema and negative validation cases | no gate record populated; all P0 gates are `NOT_RUN` |
| `Gate evidence is reproducible at the handed-off head and never weakened` | P0.2a and P0.2b | 2.2–2.3 | head, command and environment binding; gate inventory | no executed head or command; the stale-head case is untested |
| `Safety and support-claim bounds are recorded before execution` | P0.2b | 2.4 | safety record and claim matrix | LLMs off; no device, driver or model evidence; future approval absent |

**Focus coverage:** portfolio manifest and contracts (requirement 2, tasks 1.3–1.4), targets before results (task 1.4), provenance and pin (requirement 1, tasks 1.1–1.2), tri-state gates (requirements 3–4, tasks 2.1–2.3), safety (requirement 5, task 2.4).

## Open gaps

- No whole-file SHA verification or identity test exists; the manifest is header-coverage only.
- No model, hardware, device or driver run exists in P0. Qwen3.6 35B is absent and not required; the 27B asset is distinct; the DeepSeek 2/5 set is rejected; Flash-Next is beyond memory.
- No quality or performance result exists, targets are not yet numeric, no implementation or support claim is made, and the independent audit has not been performed here.
