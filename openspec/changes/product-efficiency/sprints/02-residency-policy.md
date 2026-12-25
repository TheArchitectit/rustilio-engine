# Sprint P4.2 — residency policy

**Entry / dependencies:** P1.2 graph state and admission contract, P3.2a resource contract, and an audited P4.1. No allocation on a shared host, no device or driver work, no model run; LLMs OFF. Proposed, not authorized.
**Owner role (to be assigned):** engine writer for placement and tiering. **Reviewer role (to be assigned):** independent placement auditor in a separate session; not the writer.
**Effort:** M, split across P4.2a (M) and P4.2b (S).
**Observable pass:** each requirement in [the spec](../specs/residency-policy/spec.md) has a named test; plan emitted before allocation; bytes reconcile with the resource contract; counters reproduce reported locality; row gathers match the independent reference without whole-table promotion; expert and row-table policies stay separate; reject and fallback paths explicit.
**Stop:** the resource contract lacks a budget, or the plan cannot distinguish a fit from a label. Record the blocker; never report a spilled run as a fit.
**Rollback:** use the declared non-tiered plan, keep allocations, counters and logs, and make no precision or layout change.
**Evidence:** plan, ledger and counter artifacts per workload at the reviewed head; gaps recorded, including SSD latency and GPU residency pending P5.

## P4.2a — Tier plan, routes, row gathers and read-ahead

Deliverables: per-tensor and per-segment placement plan with per-tier ledger; route order; bounded read-ahead window; hit/miss trace schema; a row-gather policy resolving each row to a checked table/row/range and fetching through a bounded page window or an ingest-verified mapped range, with no whole-table promotion by default; an independent row reference covering repeated and out-of-range ids; a logical-versus-physical amplification trace; separate expert-bank and row-table policies. Lead cell: Qwen4 primary daily/long-context (one 38,576,714,016 B GGUF in one inode under three hardlink aliases; the 23.58 GB dense-trunk carrier is not added to it; per-layer table 14,080,315,392 B at 88 B per Q5_0 row; 8 of 256 experts per routed layer, with traffic determined by visited layers, checked ranges and cache misses). Calibration: Qwen3.8 2B Q6_K. Reject cells: the Flash-Next 3-shard sets (94,525,391,424 B and 93,944,958,144 B; lookup shards 38,400,184,320 B Q5_1 or 32,000,153,600 B Q4_1 at 120 / 100 B per row; 10 of 512 experts) and the DeepSeek full plan (3-shard sum 116,838,698,912 B corrected, 1,042 tensors, `engram_embd` absent), with the 2/5 engram-table partial set separate. Flash-Next declared geometry may exercise the gather, coalescing and policy-separation tests without allocation; its full plan stays a reject.
Tests: fit plan allocates in order; over-budget plan rejects before allocation; trace reconciles with counters; zero-hit route reported; random and contiguous requests return identical bytes per id; compare actual fetches even on a tie. Include an 88-byte row crossing a page boundary, repeated ids and out-of-range reference failures. Reconcile cold and warm amplification using distinct useful bytes; flag undefined ratios. Change one window without retuning the other and record shared-cache effects. Distinguish mapping size from residency; no gather fetches a whole tall table by default.

## P4.2b — Cancellation, spill and fallback-or-reject

Deliverables: cancellation between segments; spill and re-read accounting; visible fallback versus reject decision; per-session release.
Tests: cancel mid-route stops at the boundary and releases; post-admission overrun spills or rejects visibly; no precision or layout substitution; two interleaved sessions keep separate plans and counters.
