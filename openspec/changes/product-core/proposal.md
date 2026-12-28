## Why

RUSTILIO's recorded evidence is bounded CPU slices over sparse reads: a pinned GGUF prefix and selected spans, never a whole-file-verified artifact driving a run. The code now carries the first pieces of the missing contracts: an immutable prepared-model/request-session split (`src/lib.rs` `PreparedModel`/`ModelSession`), an immutable-weight, request-owned-workspace pipeline (`src/pipeline.rs` `PreparedPipeline`/`PipelineWorkspace`), per-tensor type and block-geometry checks at GGUF index parse (`src/gguf.rs`, `tests/gguf.rs`), and an independent CPU-oracle parity primitive (`src/lib.rs` `check_parity`) with an analytic oracle (`src/main.rs`) and contrast-graph oracle tests (`tests/inkling2.rs`, `tests/smollm2.rs`, both ignored pending pinned assets). None of it has yet run over a whole-file-verified artifact, and no second-graph oracle gate is recorded as a result. Those gaps make every later benchmark, tiering and serving claim unfounded.

The owned portfolio makes the contract concrete. The engine is built small-model-first: the exact owned Qwen3.8 2B Q6_K model is the Phase 1 calibration graph, and support then grows cumulatively through the owned portfolio. Later candidates include one Qwen4-35B-A3B GGUF (38.58 GB, one inode under three hardlink names; 41 blocks, 256 experts / 8 active, hybrid SSM + attention, embedded nextn) and Muse 1.5 30B (dense, sliding-window attention, mixed quant labels) or Inkling-2-Mini (loop + SWA, GGUF and native containers) as contrast graphs. A small Qwen3-class model is a distinct compact candidate. These are header-coverage candidates only: header evidence is not proof of completeness, fit, pairing or usable context, and no loader support is assumed.

## What Changes

- Propose P1 of `local-inference-2026` as planning only: no implementation, model load, download, hardware action or sign-off.
- Define `artifact-lifecycle`: checked ingest, stable identity across aliases, shard joins, tensor-level types versus labels, one GGUF/native adapter contract, and transactional load with rollback.
- Define `graph-state`: immutable prepared model versus request-owned state, explicit operator capability matching, an independent CPU oracle, and two different owned graphs through one runtime contract.
- Fix the P1 route so P3.1/P3.2 can run in parallel and P1.2 waits for the P3.2a resource contract.

New capabilities: `artifact-lifecycle` and `graph-state`.

## Impact

Adds one proposed OpenSpec package and its two capability deltas. No source, test, build or runtime behavior changes. P1.1 is the prerequisite for P1.2 and for P4.1; P1.2 gates P2 and any later measurement claim. Beyond-memory families (Flash-Next, DeepSeek) and the partial 2-of-5 engram-table set are outside P1 execution and remain future, separately authorized tests; P1.1 records their shard and component state only and runs nothing.
