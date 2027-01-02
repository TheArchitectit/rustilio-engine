# RUSTILIO — executive review index (review-2026)

**Status:** proposed architecture, not release approval. The review covers the baseline tree `188dfde`, the snapshot-only commit `582794f` (not a baseline) and the seven baseline audits in `80db0c9`. The inventory used local metadata only. Public upstream releases were checked separately.

## Viability verdict

**Viable, conditional on evidence-first ordering.** RUSTILIO is a sound project — an independent, model-agnostic Rust inference engine that owns execution, token selection, model-local scheduling and the placement of weights/state/compute across GPU/RAM/SSD, with local serving and API in scope. The prototype proves seams (three integer fixtures, bounded CPU Qwen3.6, Inkling operator slices, one CUDA fixture), never a product cell. Proceed only through the charter's workload-class gates, keyed to header-coverage complete **owned** sets; selection is from the owned inventory, not the prototype pin. Cross-model routing, cascades and agent orchestration stay out (rad-gateway / RADICAL).

## Measured byte rationale

Qwen4-35B-A3B is the primary daily target as **one 38,576,714,016 B GGUF** (912 tensors, 30 distinct `ssm` blocks plus an embedded `nextn` layer) — not that plus a trunk. Header identity, exact: metadata-to-data `11,006,752` + root `token_embd` and other tensors `3,140,578,816` (~2.925 GiB) + `per_layer_token_embd.weight` `14,080,315,392` (128-wide packed `Q5_0`, 88 B/row) + `_exps` `21,344,813,056` (all layers incl `nextn`) = `38,576,714,016`.
Even the non-expert tensors total **16.04 GiB** before KV or workspace. But the lookup table need not be fully resident. Test row gathers separately from expert-bank caching, then measure what stays hot and how much actually crosses each tier. The remaining 2.925 GiB is a packed span, not a measured minimum VRAM requirement. The 23.58 GB trunk is a derived carrier, not a second base.

Second-graph candidate: Muse Glimmer 30B (52 blocks, window 2048) or Inkling-2-Mini (24 blocks, loop+SWA; native pack 19.37 GB / GGUF 16.53 GB). Calibration only: compact Qwen3 / Qwen3.8 2B (1.61 GB Q6_K). Beyond memory: Flash-Next mixed-type, two 3-shard sets at 94.53/93.94 GB with each final shard one 38.40/32.00 GB lookup tensor; DeepSeek 3 shards sum **116,838,698,912 B** (corrected), 1042 tensors incl `engram_gate` and `kv` but `engram_embd` absent — the 2-of-5 partial is two `engram_embd` tables, reject as a base, external companion only if a manifest proves it.

## One vertical slice

A thin end-to-end path is the first real proof: P0 pin → whole-file SHA identity on Qwen4 (P1.1) → the byte algebra on that same object (P3.2) → one graph's KV/recurrent state against an independent CPU oracle (P1.2) → one matched prefill+decode cell with a real EOS stop (P3.1). A green slice earns a seam, not a release; every later cell is a new measurement.

## Concrete anti-goals

- Not a loader project — an asset is chosen for the graph, state budget and failure mode it forces, never because a parser accepts it.
- Not cross-model routing, model cascades (rad-gateway) or agent orchestration (RADICAL).
- Not the Qwen3.6-35B prototype pin or SmolLM2 as a release path; both are bounded oracles only.
- No model name in a gate unless owned and header-coverage complete; no fit, pairing or usable context assumed.
- No silent precision, context or tier change; no budget extrapolated from a sparse carrier; no new download.
- No negative driver test on a device; no device or spec claim from a compile-only fixture.

## Kill / pivot criteria and order

**P0 first.** Then work on artifact identity (P1.1), benchmark design (P3.1a) and resource admission (P3.2a) in parallel. Once identity and admission are settled, start graph state (P1.2); packed operators (P4.1) can run alongside it once the benchmark method is fixed. Measure each real path separately. Residency policy needs both graph and packed operators; serving needs the graph and budget. Device work needs independent safety approval and a passing stock fixture before calibration. P6.1 requires actual P0–P4 results and P5 for a GPU claim.

Stop if artifact identity, independent parity or the declared memory budget fails. Preserve the failed result. A different primary model or budget requires a new decision and baseline. Without matched measurements, make no relative performance claim; without a paired on/off test, make no read-ahead claim. A failed device gate rules out that device path. P6.1 can qualify one model, but a platform claim also requires the distinct graph in P6.2a.

## Scope and validation limitations

- **Coverage:** 293 baseline paths at `188dfde` verified exactly once in the audit tables, plus 164 distinct docs across 3 other snapshots. Sampling is declared per report; CLI/box-checking is not semantic proof.
- **Secrets:** the `582794f` snapshot evidence (not a baseline) carries a secret scan that flags four tokenizer SHA literals in tree and history (8 findings). Open item, not waived.
- **Toolchain:** default `1.100.1` lacks `rustfmt`/`clippy`; the fallback `rustfmt 1.97.1` diffs in NVRTC. At audit-only `80db0c9` the identical source tree isolates 44 pass on the default; all-features `rustc` SIGSEGV during compilation, against an earlier working-tree 134 pass / 102 ignored. **Rust builds on hold; no waiver; no in-envelope GPU or LLM run exists.** The 2026-12-24 Ada fixture-parity records are out-of-envelope history labelled as such in the gap register ([GAP-011](gaps.md), "the GPU path is fixture-only" row); they support no acceptance or parity claim, and no newer outcome is assumed. *(Dated note, 2026-12-26: this hold has been superseded — builds resumed that day, and one supervised fixture-parity window on the A16 stock lane is recorded in [`docs/BENCH.md`](../BENCH.md); the nvdriver lane is still NOT_RUN. The hold sentence above is retained as this review's original finding.)*

## Index

**Audits (7):** [core](audit/core.md) · [driver](audit/driver.md) · [qwen](audit/qwen.md) · [inkling-a](audit/inkling-a.md) · [inkling-b](audit/inkling-b.md) · [research-a](audit/research-a.md) · [research-b](audit/research-b.md)

**Snapshot reports (9):** [snapshots/](snapshots/) — `logs0`–`logs4`, `queues`, `research`, `spec-diffs`, `wave`

**Reviews:** [engine comparison](engine-comparison.md) · [gap register](gaps.md) · [legacy crosswalk](legacy-crosswalk.md) · [all-OpenSpec review 2026-12-26](all-openspecs-review-2026-12-26.md)

**Design substrate:** [local models](local-models.md) · [platform charter](platform-charter.md)

**Proposed umbrella:** [`local-inference-2026`](../../openspec/changes/local-inference-2026/proposal.md) — [design](../../openspec/changes/local-inference-2026/design.md) · [sprint plan](../../openspec/changes/local-inference-2026/sprint-plan.md) · [tasks](../../openspec/changes/local-inference-2026/tasks.md) · [traceability](../../openspec/changes/local-inference-2026/traceability.md)

**Child plans (7):** [P0 evidence](../../openspec/changes/product-evidence/sprint-plan.md) · [P1 core](../../openspec/changes/product-core/sprint-plan.md) · [P2 loopback](../../openspec/changes/product-loopback/sprint-plan.md) · [P3 measurement](../../openspec/changes/product-measurement/sprint-plan.md) · [P4 efficiency](../../openspec/changes/product-efficiency/sprint-plan.md) · [P5 accelerator](../../openspec/changes/product-accelerator/sprint-plan.md) · [P6 release](../../openspec/changes/product-release/sprint-plan.md)

## Non-claims

No implementation, measurement, hardware run, model load, download, support cell, acceptance of any existing tree, or sign-off. Header facts are candidates, not completeness or fit; thresholds are unratified hypotheses; the parity inventory stays open; the alternate driver is a separate self-authorized track. Every run named in the linked plans is a proposed future experiment.
