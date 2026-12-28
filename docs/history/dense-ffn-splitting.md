> Historical only: `70a7a78a3629cf75b69acdbb1d83a9d4b1caa8da` (`docs/research/dense-ffn-splitting.md`). Not current evidence, instructions or authorization.

# Dense 27B/30B “expert-like” splitting — research synthesis

**Date:** 2026-12-24
**Scope:** research only. No weights were downloaded, no numerical path changed.
**Question:** can Meta Muse-Glimmer 1.5 30B and a dense Qwen 27B be split
“like experts” in the way Qwen3.6-35B-A3B and Qwen3.8-Flash-Next split their
MoE experts?

## Bottom line

Not under one narrow set of constraints: bit-exact output, all FFN shards active
for every token, and single-token batch-1 decode on one 16 GB GPU. Under those
constraints a dense FFN has no router, so **every shard participates in every
token**; splitting can reduce per-device capacity and enable parallel compute,
but it cannot skip weights or reduce total per-token work. Calling it
expert-like is misleading unless it is explicitly described as tensor-parallel
pseudo-experts.

That is a proof about one claim, not a verdict on the project. The open
research question is which lever changes the traffic/quality/latency equation,
and what evidence would prove it. Candidate levers, tracked separately:

1. **Amortize the weight pass** with speculative decoding, MTP/DFlash-style
   multi-token prediction, prompt-lookup drafting or self-speculation. The
   verifier keeps output lossless; accepted tokens per weight pass multiply
   effective throughput.
2. **Batch the weight pass.** Dense weights are shared by every sequence in a
   batch. Even a small batch turns a memory-bound decode into a compute-bound
   one; the serving shape matters more than the single-request split.
3. **Create effective sparsity with bounded loss.** Cluster FFN neurons into
   expert-like banks, learn or derive a cheap router, select top-k intermediate
   neurons, and carry a residual correction. This changes output and therefore
   needs its own quality evidence, not a parity claim.
4. **Change the data path.** Keep quantized weights packed, stream with
   GPUDirect Storage or P2P, overlap read-ahead with compute in an async ring,
   and remove per-projection synchronizes. Best-case bandwidth is a design
   input, not a measurement.
5. **Fit the model at a lower quant.** IQ3/IQ2-class codecs plus the missing
   GGML decoders can remove the capacity wall before any split is attempted.

Each lever gets the same treatment: a falsifiable experiment, the smallest
runnable gate, and a kill criterion agreed before implementation.

- Dense Qwen27B Q4 FFN traffic is ~10.5 GB/token; dense Glimmer Q4 is ~11.7
  GB/token. Qwen3.6-35B-A3B active traffic is ~1.8–2.6 GB/token.
- In the illustrative placement budget, dense Q4 packs fit host RAM but not
  usable VRAM. Host offload is the practical single-GPU path; SSD streaming is
  a cold-load/oversize fallback (>2 s/token floor), not a decode tier.
- Real MoE is the architecture that matches the efficiency goal. Dense models
  fit better through lower quant (Q3/IQ3) or conventional offload.

## Exact targets inspected

| Model | Architecture | Pack inspected | Dense FFN share |
| --- | --- | --- | ---: |
| Muse-Glimmer 1.5 30B | `muse-glimmer`, 52 layers, H=6656, I=19968, 39 sliding + 13 full attention, SwiGLU, gated attention, vision separate | `ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF` @ `50d3ef7c`, IQ2_XS 10.99 GB | 6.282 GB of 10.976 GB packed (57.2%) |
| Qwen3.8-27B (assumed “Qwen 27B”) | `qwen3_5`, 64 layers, H=5120, I=17408, 48 linear + 16 full attention, SwiGLU | `ISTA-DASLab/Qwen3.8-27B-GSQ-RCO-GGUF` @ `b00a7708`, IQ2_XS 8.42 GB | 5.184 GB of 8.412 GB packed (61.6%) |

The repository does not pin either model. “Qwen 27B” must be confirmed against
Qwen3.8-27B, Qwen3.6-27B or another revision before implementation.

### Hard blocker

Both GSQ-RCO packs use GGML types the engine does not accept: IQ1_S, IQ1_M,
IQ2_XXS, IQ2_XS, IQ2_S, IQ3_XXS, IQ3_S, IQ4_XS, Q2_0, Q2_K, Q3_K. `src/gguf.rs`
currently indexes only F32/BF16/Q8_0/Q4_K/Q5_K/Q6_K/NVFP4, and Candle 0.11.1
has no IQ*/Q2_0 kernels. The packs fail at index time, before any split runs.

## Split that is mathematically defensible

For `H` hidden and `I` intermediate, with 256-element shards (both models are
divisible by 256):

- shard `s` owns intermediate columns `[a_s, a_{s+1})` of gate/up;
- it computes `silu(gate_j) * up_j` for its own `j`;
- the matching down rows are reduced in explicit shard order.

In GGUF layout gate/up are contiguous row ranges; down is a column strip per
output row (or a derived block-preserving shard file). No quant block is split,
so packed bytes and decoded values are unchanged.

Exact versus rounded:

- gate/up values, activation, and the one-shard control can be bitwise equal to
  the scalar CPU reference;
- multi-shard down is exact in real arithmetic but not bitwise equal, because
  the single `f32` accumulator is re-associated. It needs an independent FP64
  oracle plus a stated tolerance, not the existing bit-exact claim.

## Illustrative placement arithmetic

| Plan | Dense 27B Q4 | Verdict |
| --- | ---: | --- |
| Fully resident in 16 GB | 16.56 GB | does not fit with workspace/KV |
| Q3/IQ3 resident (~10.9 GB) | fits | simplest option if quality acceptable |
| 12 GB GPU + 4.56 GB host over PCIe | ~163–228 ms/token transfer floor | capacity fix, not speed |
| Full SSD stream at 4.5–6.5 GB/s | 2.6–3.7 s/token | unusable for decode |
| Two-GPU tensor shards | ~12–17 ms/token ideal | needs a second GPU and async collectives |

## Minimal falsifiable experiment

Before any whole-layer, device or performance claim:

1. Pin one pack, revision and quant; add only the decoders that layer needs.
2. Take Glimmer L0 or Qwen27 L0 with a supplied hidden vector.
3. Compare 1-shard, 2-way and 4-way splits against the scalar CPU path and an
   independent FP64 oracle; gate gate/up/activation bitwise and the multi-shard
   down with an explicit error envelope.
4. Inject a late down-strip read failure; require no output and exact retry.
5. Kill the idea if it does not beat conventional host offload at batch 1, or
   if it cannot stay inside the pre-agreed error envelope.

One layer is 89.3 MB (Glimmer) or 59.9 MB (Qwen27) at IQ2_XS.

## Engine seam

The additive seam is a validated dense-FFN plan plus a prepared operator that
uses existing backend handles. Runtime, `Cpu::matvec`, the MoE paths and the
GGUF reader stay untouched; the new code owns shard descriptors, range
validation, canonical assembly and fail-closed rollback. Copied GGUF shards are
the first storage model; in-place column strips need a new checked reader.

## Owner decisions required

1. Confirm the exact Qwen 27B model/revision and both pack/quant tiers.
2. Confirm text-only first; Glimmer vision/mmproj/DFlash are separate scope.
3. Choose codec strategy: implement the pinned IQ*/Q2_0 decoders, or choose a
   supported-codec pack for the first proof.
4. Accept that multi-shard down is tolerance-gated, not bit-exact.
5. Set the useful-rate threshold and kill criteria before implementation.
6. Choose storage shape: copied shard files or in-place block-preserving strips.

**Recommendation:** do not implement dense “expert routing” as if it preserved
the model. Sequence the levers by proof cost: (1) add the missing codecs and fit
the model at a lower quant, (2) prove a real CUDA device path and a quantized
operator, (3) measure batch and speculative amortization on a pinned model,
(4) prove or kill bounded-loss pseudo-experts with an independent quality
ledger. Real MoE expert caching remains the strongest known path; it does not
close the dense path, it sets the bar the dense levers must beat.
