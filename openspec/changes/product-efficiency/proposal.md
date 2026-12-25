# Product efficiency (P4) — proposed

Status: proposed child of `local-inference-2026`. Nothing here is implemented, measured or accepted; no model run, pack download, device or driver work is authorized by this package. LLMs OFF.

## Why

The roadmap in [architecture](../../../docs/architecture.md) targets ultra-efficient inference for large models on constrained consumer hardware by tiering weights, state and compute across GPU memory, RAM and SSD, reading ahead, and keeping operators interchangeable. Current evidence covers bounded scalar CPU paths and fixture projections only; there is no packed real-model operator contract, tier policy, read-ahead, spill or cancellation path. Without them, P3 measurement cells can differ in layout and placement, and a claimed fit is a label rather than a checked plan.

Existing checkpoints drive the design, not loader support. No figure below is measured; each carries its evidence class and basis. Primary daily tool/long-context: Qwen4 35B-A3B, a 38.58 GB single GGUF with 3 hardlinks, hybrid 8/256 experts, SSM+attention and embedded nextn (inspected: header and manifest metadata; per-tensor decode layout unverified; fit unverified). Second-graph candidate: Muse Glimmer 30B dense with mixed per-tensor quants (inspected: header labels; mixed-width decode inferred from those labels, not measured), or Inkling-2-Mini loop/SWA (inspected: GGUF and native manifests). Calibration: Ling 8.41 GB Q8 8/128 hybrid (inspected: header) and the Qwen3.8 2B Q6_K calibration graph (inspected: header label); a compact Qwen3 is a distinct candidate, not the calibration. Beyond memory: Flash-Next ~94 GB 10/512 and DeepSeek 116.84 GB 6/384 with engram_embd tables absent from the 3-shard set (inspected: shard listing; completeness unverified; fit unverified), with a partial 2/5 engram-table set kept as a separate reject. Qwen3.6 35B UD-Q4_K_XL is historical only, not a candidate; the 27B is a different model. Header evidence is inspected metadata only and is not proof of completeness, fit, pairing or usable context.

## What Changes

- P4.1 `packed-operators`: checked per-tensor packed layout, kernel conformance to an independent CPU oracle, heterogeneous quant capability matching, bounded scratch.
- P4.2 `residency-policy`: explicit GPU/RAM/SSD tier plan, route locality with bank hit/miss traces, bounded read-ahead, cancellation, spill accounting, and a visible fallback-or-reject decision.
- Both consume the P3.2a resource contract and P3.1a benchmark design. Neither adds a model loader, downloads a pack, runs a model, or qualifies a device.

## Impact

Design-only now. Later work touches model-adapter metadata, operator dispatch and placement, not the shared generation loop. No support, fit or performance claim is made; P5 device and P6 release gates remain separate.
