# Tasks — product evidence (P0)

## P0.1a — pin and provenance

- [x] 1.1 Create the baseline ledger record with the full `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` identity, the `258b785db9ba3a2cedd95996c3157655021e5675` docs-only distinction, and the excluded working-tree drift. Evidence: [ledger.md](ledger.md) Sec. 1–2; independent audit PASS, [review note](reviews/2026-12-27-p01a.md).
- [x] 1.2 Record reference provenance for Strata v0.2.38, Basalt v0.11.0 and the llama.cpp and Ollama references, and index every `docs/review-2026/snapshots/*` file as non-baseline evidence with supersession. Evidence: [ledger.md](ledger.md) Sec. 3–4; independent audit PASS, [review note](reviews/2026-12-27-p01a.md).

## P0.1b — portfolio manifest and workload contracts

- [ ] 1.3 Create manifest rows for Qwen4, Muse, Inkling, Ling, compact Qwen3 and Qwen3.8 2B Q6_K, Flash-Next and DeepSeek with the identity tuple, coverage state, aliases, duplicates, unknown fields and rejected sets, including the DeepSeek 2/5 partial set and the absent historical 35B.
- [ ] 1.4 Create workload contract rows for primary daily, second graph, calibration and beyond-memory classes, declaring quality and performance targets before results, and add a check that no header-only, partial, aliased or absent asset is described as complete, fit, paired or usable.

## P0.2a — tri-state gate schema

- [x] 2.1 Define the tri-state gate record and rejection cases for blank, `SKIP`, `PASS` without output, stale head and retry-to-green. Evidence: [gate-contract.md](gate-contract.md) Sec. 1 and Sec. 4; independent audit PASS, [review note](reviews/2026-12-27-p02a.md).
- [x] 2.2 Record the head, command and environment binding and the no-weakening rule in the gate contract. Evidence: [gate-contract.md](gate-contract.md) Sec. 2 and Sec. 3; independent audit PASS, [review note](reviews/2026-12-27-p02a.md).

## P0.2b — gate inventory, safety and review

- [ ] 2.3 Seed the P0 gate inventory with every current result as `NOT_RUN` and a named blocker, owner role and expiry, never inventing any of them.
- [ ] 2.4 Record safety bounds and the support-claim matrix: LLMs off, no device or driver action, no negative test on a device, no model read or run, no download, and rows for metadata, snapshot, prototype and measured cell.
- [ ] 2.5 Have an independent reviewer audit every spec scenario, then update traceability with exact requirement names, tasks, evidence and open gaps.
