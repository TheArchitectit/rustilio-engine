# Traceability — product efficiency (P4)

Requirement names below are the exact `### Requirement:` headings in the capability specs. This change is heading-only (no ID markers) and `openspec/gate-config.json` stays advisory. No evidence row is complete: all cells are planned tests for proposed sprints.

| Requirement (exact heading) | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Packed tensors are addressed by checked physical ranges | P4.1a | 4.1a.1–4.1a.5 | Descriptor accept plus truncated/overlap/misaligned/label negatives; stable identity across two loads | Pack bytes not inspected yet; no artifact identity recorded |
| Each packed operator matches its declared quantization | P4.1b | 4.1b.1–4.1b.3, 4.1b.5 | CPU oracle differential per family on pinned ranges; mixed-quant dispatch test | Oracle coverage per family unproven; no model executed |
| Operator scratch is bounded and declared | P4.1b | 4.1b.4–4.1b.5 | Under-budget success and over-budget failure before allocation; repeated-call growth check | Long-context and fused-shape scratch unmeasured |
| Tier placement is a plan, not a label | P4.2a | 4.2a.1–4.2a.3, 4.2a.5 | Plan-before-allocate test; ledger reconciliation; beyond-memory reject cases | No fit measured on target hardware; P3 cells pending |
| Route locality is traceable to counters | P4.2a | 4.2a.4 | Hit/miss and byte counter reconciliation; zero-hit route report | SSD latency and read-ahead benefit unmeasured |
| Row gathers resolve checked rows without promoting whole tables | P4.2a | 4.2a.6, 4.2a.10 | Random-versus-contiguous and bounded-page-versus-mapped tests; out-of-range negative; Qwen4 14,080,315,392 B table at 88 B/row and Flash-Next 38,400,184,320 / 32,000,153,600 B shards at 120 / 100 B/row as unpromoted cases | No gather exercised on an owned table; geometry is header-measured |
| Gather rows match an independent reference including repeats and out-of-range | P4.2a | 4.2a.7 | Pinned-id parity, repeated ids and out-of-range typed-failure parity; distinct-row count | Independent row reference not authored; tolerance undeclared |
| Access traces separate logical from physical amplification | P4.2a | 4.2a.8 | Cold/warm ratio; logical versus distinct rows versus physical bytes; zero-hit report | Absolute traffic depends on page cache and OS read-ahead; only the ratio is comparable |
| Expert banks and row tables use separate placement and coalescing policies | P4.2a | 4.2a.9 | Per-layer expert IDs, checked ranges, hits, misses and transferred bytes (Qwen4 8/256; Flash-Next 10/512; DeepSeek 6/384); policy-independence test | Routing fractions are not measured traffic |
| Cancellation and spill are visible and reversible | P4.2b | 4.2b.1–4.2b.3 | Mid-route cancel and release; post-admission overrun; two-session isolation | GPU spill not exercised; P5 qualification needed |

Open gaps carried forward: P3 must repeat its measurements per path once P4.1/P4.2 exist; P5 device qualification and P6 release are separately gated. No listed model is claimed complete, supported or fitting; header metadata only. The 2/5 engram-table partial set is a reject case. The alternate kernel driver is an independent HOLD and is not a dependency.
