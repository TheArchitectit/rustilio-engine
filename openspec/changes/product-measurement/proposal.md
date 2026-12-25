# Product measurement (P3)

## Why
The roadmap promises ultra-efficient inference on consumer GPU/RAM/SSD, but the tree has no frozen measurement contract. Without pre-declared baselines, cells and quality gates, a later tiering or operator change can look faster by changing model, quant, context, feature state, page state or sample selection. Without a resource algebra, a plan can fit only by overcommitting memory and discovering it at allocation. P3 fixes both before paths exist.
This is a docs-only proposed P3 child of `local-inference-2026`. Owned model metadata drives the workload design; it is not loader support, a run claim or a quality claim. Local serving is in scope; cross-model routing, cascades and agent orchestration are not. The engine boundary is in [architecture](../../../docs/architecture.md); product scope is in the [pinned parity inventory](../../../docs/parity/strata-v0.2.38.md).

## What Changes
- Add capability `matched-benchmark`: pre-run cell key and manifest, declared baseline and methodology, cold/warm separation, prefill/TTFT/actual decode, percentiles with n, and quality kept separate from speed.
- Add capability `resource-accounting`: per-tier budget algebra, weight/state/scratch/read-ahead terms, long-context step checks, physical versus logical bytes, IO and hit/miss counters, and fail before allocation.
- Add `design.md`, `tasks.md`, `traceability.md`, `sprint-plan.md`, two spec deltas and the P3.1/P3.2 briefs. No source, model read, model run, download, hardware, driver, device, service or signoff; LLM execution remains off.

## Impact
P3.1 and P3.2 start in parallel after P0. The P3.2a resource contract gates P1.2 and P4.1 in parallel, and also P4.2; measurements repeat per available path. P6.1 may not claim an envelope without these records. The only artifacts are planning files.
