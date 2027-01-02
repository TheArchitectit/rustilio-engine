# Design — product efficiency (P4)

## Decision

Two seams, judged by P3 measurement: operators consume packed per-tensor buffers with checked descriptors, and placement comes from a policy that emits a plan before allocation and records its own reads. Requirements live in [packed-operators](specs/packed-operators/spec.md) and [residency-policy](specs/residency-policy/spec.md); no implementation is implied.

## Packed layout

A descriptor carries quant/dtype, block size, shape, byte offset and length, row alignment and hash. Ingest checks ranges against the inspected file, rejects overlap and truncation, and treats a header label as a claim, never as decoded bytes. The descriptor set is immutable model identity for a run; request state never mutates it.

One operator contract per quant family. `OperatorCapability` and `PackedOperator` implement that seam for F32 and Q6_K in `src/artifact/gguf/packed.rs`; every other family refuses dispatch. Each kernel decodes its own block layout and is compared with an independent CPU oracle on pinned ranges before graph use. Per-tensor heterogeneous quants select by declared capability; there is no global "model quant" shortcut and no silent conversion. `decode_row` receives packed input, FP32 output and scratch from the caller, so the operator performs no allocation. Q6_K declares 64 scratch bytes for sixteen group factors and F32 declares zero. Capability, shape and the supplied tier budget are enforced before weight reads. The recovered replay surfaces remain enumerated in [recover-packed-dense](../recover-packed-dense/traceability.md) and [recover-cpu-verification](../recover-cpu-verification/traceability.md); they are reference leads, not hidden dependencies of this implementation.

## Residency

The policy assigns each tensor or segment to GPU memory, RAM or SSD and emits a per-tier byte plan with a declared fallback and reject threshold before allocation. Routes define read order; read-ahead is a bounded window per route, not automatic prefetch. Segment hits, misses, bytes read and spilled or re-read bytes are counters, so a locality claim is reconcilable with its trace.

Cancellation is checked at declared segment boundaries. If the plan does not fit, the engine takes the declared visible fallback or rejects with a budget error; an unapproved precision, layout or context reduction is not a fallback. The 2/5 engram-table partial set is a reject case, not a usable fit.

## Row gathers and expert banks

A gather is a fetch of rows, not a table: each row resolves to `(table identity, row id, checked byte range)` and is read through a bounded page window or an ingest-verified mapping; a tall per-layer table is never promoted whole by default. Gather values are checked against an independent row reference with repeated and out-of-range ids. Expert banks are placed and read under a separate policy whose unit is the per-expert packed sub-tensor, so a gather coalescing change cannot silently retune expert read-ahead. Qwen4's 14,080,315,392 B per-layer table at 88 B per row and Flash-Next's 38,400,184,320 B / 32,000,153,600 B lookup shards at 120 / 100 B per row are the tall-table cases. Envelope is aggregate tier capacity; per-model fit means one whole model resident. Each Flash shard alone is 1.86–2.24× a 16 GiB envelope, and the Qwen4 per-layer table (`per_layer_token_embd.weight`, one 14,080,315,392 B Q5_0 table at about 13.11 GiB) combines with the ~2.925 GiB spine to ~16.04 GiB before experts, KV, or workspace, so per-model fit exceeds the 16 GiB envelope; promotion of any whole table is not a legal default. Unverified (the contributor's issue #3 header self-report only; no owned metadata dump exists in this repo): a `qwen4exp.ple.layers = [1]` binding and 16 n-gram hash heads packed into that one table - recorded as a lead for a future owned `inspect-gguf` capture, not relied on here. See `openspec/changes/external-pr4-integration/addendum-pr4-design-claims.md`.

## Interfaces and tradeoffs

Proposed seam names only: `TensorDescriptor`, `OperatorCapability`, `ScratchBudget`, `TierPlan`, `RouteTrace`, `BudgetDecision`. Byte offsets permit mmap and SSD read-ahead but demand strict validation; per-tensor dispatch caps fusion; a visible reject is less convenient than a silent small fallback but keeps cells comparable; read-ahead trades RAM for latency and is therefore budgeted.

## Boundaries

P4.1a descriptor/layout, P4.1b quant/scratch, P4.2a plan/routes/row gathers/read-ahead, P4.2b cancellation/spill/fallback. Local serving stays in scope; cross-model routing, cascades and agent orchestration do not. P5 owns device qualification, including any stock-GPU run after the safety preflight; the alternate kernel driver is a separate self-authorized track, not required and not implemented here.
