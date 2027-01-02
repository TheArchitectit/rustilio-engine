# Proposal — local inference 2026

## Why

RUSTILIO's checked evidence is a serial CPU prototype: three integer fixtures,
a bounded Qwen3.6 CPU path, bounded Inkling operators, and offline CUDA
compilation with no model executed on a device. The declared product is
ultra-efficient local inference for large models on constrained consumer
hardware: tiering across GPU memory, system RAM and SSD, read-ahead,
interchangeable Rust operators, and the engine's own local serving. None of that
has a workload contract, a measured resource budget, or a release gate.

Planning has also drifted. Prototype artifacts, a Qwen3.6-35B pin that is not in
the local store, and branch snapshots with overlapping changes were being read
as if they defined the product. The pinned parity inventory lists every row as
foundation-only or open, and the gap register ranks the blocking gaps. What was
missing is one planning-only package that makes the owned models the design
substrate, declares targets before results, and orders the work so a release
claim cannot be assembled from a prototype.

## What Changes

- Add the planning-only parent change `local-inference-2026`, with 15
  capabilities across phases P0–P6, grouped as 14 child sprints in 13 numbered
  stages; every child brief defines two sub-sprints (28 total).
- Record the owned portfolio that drives the design: Qwen4-35B-A3B as the
  primary daily target, a distinct second graph from Muse 1.5 30B or
  Inkling-2-Mini, Ling-3.0-tiny for MoE isolation, compact Qwen3 candidates and
  a separate Qwen3.8 2B for calibration, and Flash-Next / DeepSeek as
  beyond-memory tests. The 38.58 GB Qwen4 base is a header-complete candidate
  that requires no extra trunk. The 2026-12-28 D-LI-02 phased record makes the
  first implementation path small-model-first on the owned Qwen3.8 2B Q6_K
  artifact, then adds model support cumulatively; the larger primary and
  second-graph candidates are later phases, not deleted. Loader support is not
  a selection criterion and no asset is acquired.
- Fix the product-inference boundary: product inference is GPU-only on open
  GGUF. The CPU is a test phase only — fixtures, prototypes and the independent
  same-artifact oracle — with no CPU product backend, serving path or fallback;
  RAM and SSD staging remain allowed. D-LI-06 is resolved for the GPU
  requirement: every release claim includes the GPU envelope, so measured P5
  including the same-cell P5.2 primary qualification is mandatory before P6.1.
- Declare workload contracts and tri-state gates before implementation:
  deterministic quality parity against an independent same-artifact reference,
  separately scored task/tool quality and logits, performance targets before
  results, reference provenance, resource algebra, admission/context policy,
  and safety.
- Order the child sprints and their sub-sprints by dependency, not numeric phase
  order: evidence first, then the artifact core with the resource contract and
  benchmark design in parallel, then graph state and packed operators in
  parallel, then the P3 measurements, residency and serving. Device
  qualification is independent after all P0 and runs alongside core work; then
  calibration parity, accelerated inference and release.
- Propose concrete daily-driver numeric thresholds as hypotheses for owner
  ratification; the 12 tok/s decode figure is an early feasibility hypothesis,
  not the daily target, and none is a measurement or a decision.
- Add only the `release-evidence` requirement delta here. The other capability
  specs and sprint briefs are separate child deliverables linked from
  [`sprint-plan.md`](sprint-plan.md), not duplicated in this package.
- Add a small proposed, planning-only entry to
  [`openspec/SPRINTS.md`](../../SPRINTS.md). The active queue and the active
  `alternate-driver-support` change are unchanged.

## Capabilities

### New Capabilities

Phase P0 — product evidence:

- `baseline-ledger`: one pinned baseline revision, historical snapshots as
  history rather than merge candidates, and a portfolio manifest with workload
  contracts, reference provenance and declared targets.
- `gate-integrity`: PASS / FAIL / NOT_RUN gates with owner, reason and expiry;
  exact gate matching; no green from an absent or stale run.

Phase P1 — product core:

- `artifact-lifecycle`: checked ingest and stable identity, shard joins,
  tensor-level types versus filename labels, and the native plus GGUF adapter
  contract.
- `graph-state`: immutable model versus request state, operator capability
  matching, an independent CPU oracle, transaction/rollback, and two graph
  contracts on one runtime (primary hybrid plus a materially different contrast
  graph).

Phase P2 — product loopback:

- `text-contract`: templates, stops, reasoning and structured tools, malformed
  inputs, SSE/JSON differential tests, and declared API/SDK limits.
- `request-lifecycle`: overlap, cancellation, backpressure, per-session
  isolation and a bounded scheduler.

Phase P3 — product measurement:

- `resource-accounting`: the P3.2a algebra, admission contract and
  fail-before-allocation, then P3.2b measured counters, physical versus logical
  bytes and long-context steps.
- `matched-benchmark`: P3.1a method declared before runs and P3.1b execution
  with cold/warm pages, prefill, TTFT, actual decode, percentiles, comparable
  cells and quality.

Phase P4 — product efficiency:

- `packed-operators`: packed per-tensor layout and kernel conformance, bounded
  scratch, and heterogeneous quant types.
- `residency-policy`: GPU/RAM/SSD tier policy, route locality and bank-hit
  traces, read-ahead, cancellation, spill, and visible budget fallback versus
  reject.

Phase P5 — product accelerator:

- `device-qualification`: P5.1a attempts the stock fixture on a qualified device
  with no support assumed and stops on a missing or nonpassing fixture; P5.1b
  matches a real Qwen3.8 2B Q6_K calibration path to its P1.2 CPU reference.
- `accelerated-inference`: GPU-only backend contract with no silent CPU
  fallback; P5.2 adds general backend coverage, measured transfer, an explicit
  multi-device split plan, the primary and rollback. The same-cell P5.2 primary
  qualification is mandatory before P6.1.

Phase P6 — product release:

- `release-readiness`: a daily-usable large owned model on the GPU product path
  as a P6.1 one-model milestone, with the measured P5 result including the
  same-cell P5.2 primary, quality, tool, error, sustained performance, packaging
  and operator controls.
- `expansion-qualification`: P6.2a proves a distinct second graph in a separate
  release-envelope rerun on the GPU product path against the independent CPU
  oracle, mandatory for any platform claim and with no credit from P5.2's
  second graph; P6.2b keeps native containers, vision embedding parity,
  speculative verifier-only differential, wider product surfaces and
  multi-device separate, each gated independently.

Cross-cutting:

- `release-evidence`: the rules that make a release claim traceable to a tested
  cell, keep evidence classes separate, require measurement on a complete owned
  artifact, gate expansions separately, and exclude private or secret material.

## Impact

Documentation only. No source, build, test, CI, service, driver, device or model
change. No download, model load or hardware run. LLMs remain off; every
experiment in this package is proposed for a future authorized window. No
support claim or sign-off is made. The alternate kernel-driver research remains
a separate self-authorized track and is not required by this plan. The proposed registry
entry authorizes nothing.

The engine boundary is unchanged: local inference and serving are in scope;
cross-model routing and cascades remain with rad-gateway and agent
orchestration remains with RADICAL. See [`design.md`](design.md) for the
architecture and critical path, [`tasks.md`](tasks.md) for the unchecked work
queue, and [`traceability.md`](traceability.md) for the mapping to every parity
row.
