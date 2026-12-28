> Historical only: `70a7a78a3629cf75b69acdbb1d83a9d4b1caa8da` (`docs/research/dense-ffn-efficiency-levers.md`). Not current evidence, instructions or authorization.

# Dense 27B/30B efficiency levers — assessment

**Date:** 2026-12-24
**Companion:** `dense-ffn-splitting.md` (constraints and partition math)
**Rule:** every number here is a design estimate unless labelled measured. No
target-model adapter or CUDA device execution exists yet.

## The equation

Dense batch-1 decode reads the packed weights every token:

```text
bytes/token = W(1 + rho) / (b * E[N])       W = packed weight bytes
t_round    = W/BW + m*c + D/BW              rho = draft bytes / W
S          = EN (`1+r`) / (1 + m*r + rho)    r = compute / memory time
```

The levers act on different factors: `E[N]` (speculation), `b` (batching),
`W` (quantization/sparsity), `BW` (data path). None is closed; each has a proof
cost and a kill criterion.

## 1. Speculation / MTP — multiply tokens per weight pass

Greedy verifier formula, acceptance `alpha` per position, lookahead `L`:

```text
E[N] = sum(i=0..L) alpha^i = (1 - alpha^(L+1)) / (1 - alpha)
```

Dense Qwen27 Q4 (16.56 GB/token) effective traffic:

| alpha | L=2 | L=4 | L=8 |
| ---: | ---: | ---: | ---: |
| 0.5 | 9.46 GB | 8.55 GB | 8.30 GB |
| 0.7 | 7.56 GB | 5.97 GB | 5.18 GB |
| 0.9 | 6.11 GB | 4.04 GB | 2.70 GB |

Real MoE Qwen3.6 active traffic is 1.8–2.6 GB/token. Dense reaches that only
near `alpha=0.9, L=8`; realistic prose at 0.7 stays 2–3x above MoE. Batch 8
without speculation already reaches 2.07 GB/token.

Lossless rules: verifier computes every proposed position; accept the matching
prefix; emit the verifier argmax at first mismatch; emit a bonus on full
acceptance; commit KV/recurrent state only through accepted tokens. Rejected
drafts must not emit or stop. Qwen3.8 has 48 linear-attention layers whose
recurrent state needs snapshot/restore, not just KV truncation. A 90-degree
optimistic corner is useless without cheap drafting: an autoregressive drafter
costs `L` weight passes and erases the gain; prompt lookup is free but only
helps repetitive/edit-heavy text.

**Smallest proof:** add multi-token verify + rollback to the SmolLM2 session,
use prompt-lookup drafting, and require exact baseline token IDs/text/stop on
fixed prompts. Then measure observed `E[N]` and bytes/emitted token. No dense
adapter required.

## 2. Batching — amortize the pass, not the model

Weight bytes are shared by a batch; compute scales with B. Roofline:

```text
B* = P_eff * b_w / (2 * M_bw)
```

RTX 4080 class, `b_w ~ 0.61 B/param`, 716.8 GB/s: `B* ~ 4.3` at 10 TFLOP/s,
`8.6` at 20, `42.8` at 100. Qwen27 Q4 single-step memory floor is 23.1 ms
(43 tok/s); batched aggregate reaches the compute ceiling above ~8 tokens.

| Shape | Qwen27 aggregate ceiling | Single-request latency |
| --- | ---: | ---: |
| 1 GPU + 4.56 GB host overflow | ~370 theoretical, ~50–220 at 4k context | 182–228 ms |
| 2-GPU layer pipeline | ~740 | ~23 ms + handoff |
| FFN row shards on 2 GPUs | ~542 | 16.4–19.0 ms |

The two-GPU layer pipeline is the best aggregate shape and needs continuous
batching with no per-request sync. The single-GPU answer is a resident lower
quant (Q3/IQ3 ~10.9 GB), not Q4 overflow. FFN row shards win single-request
latency but replicate non-FFN work and KV.

Engine requirements: bounded queue, worst-case admission budgets, batched
prefill/decode API, block KV allocator, fair batch formation, cancellation at
step boundaries, per-session state isolation. None exists; the runtime is one
synchronous request.

**Smallest proof:** batched SmolLM2 decode with `B in {1,2,4,8,16}`, exact
token IDs vs the single path and oracle, fresh-process memory and separate
decode-only timing. Flat scaling means compute/overhead-bound; report it.

## 3. Derived pseudo-experts — create sparsity with bounded loss

Block-aligned neuron banks keep 256-element quant blocks intact. All-bank
selection is the exact identity; top-R selection is an approximation and needs
its own quality ledger, never a parity claim.

Oracle output-energy ceiling on pinned SmolLM2 (30 layers, 360 real positions,
6 banks of 256), measured 2026-12-24:

| Banks kept | Mean residual norm | Max | Cancellation kappa |
| ---: | ---: | ---: | ---: |
| 1 of 6 | 0.803 | 1.018 | 0.371 |
| 2 of 6 | 0.667 | 0.901 | 0.305 |
| 3 of 6 | 0.545 | 0.738 | 0.248 |

Naive bank routing is dead on SmolLM2: the oracle itself loses most of the FFN
signal. Bank outputs cancel strongly (kappa ~0.25–0.37). This does **not** kill
the method on 30B/27B, where FFNs have 68–78 banks; it sets the test the target
must pass first. A learned router cannot beat the oracle.

**Target proof:** repeat the oracle ceiling on exact target activations at the
intended budget. If it loses >50% of output norm, kill bank routing for that
model. If it survives, fit a closed-form linear router (ridge, no fine-tuning)
and run the L1–L5 quality ladder: exact-match, logit margin, NLL/KL,
long-generation drift, held-out prompt strata.

## 4. Data path — stop expanding and bouncing weights

Current CUDA path uploads FP32 and synchronizes per projection. Q4 packed vs
FP32 is ~7x bytes; that expansion alone is fatal on 16 GB/PCIe 4.0.

Highest-leverage change: persistent packed weights (VRAM subset + pinned host
overflow), pinned double/triple-buffered async ring, O_DIRECT/prefetch reader,
copy/compute streams with events, on-device dequant inside the unchanged
ascending-column row dot, one sync per token. Numerical operators unchanged.

| Placement (Qwen27 Q4, 16.56 GB/token) | Ceiling |
| --- | ---: |
| Fully VRAM (does not fit) | ~37 tok/s |
| 12 GB VRAM + 4.56 GB host, async PCIe4 | ~5.3 tok/s |
| All host over PCIe4 | ~1.5 tok/s |
| Single NVMe, cold | ~0.4 tok/s |
| 4-drive NVMe RAID0 | ~1.5 tok/s |
| Two GPU tensor shards | ~60–74 tok/s |
| Q3/IQ3 resident in 16 GB | ~56 tok/s |

Consumer RTX 4080 has no GDS direct mode, no GPUDirect RDMA, no NVLink. Pinned
async rings and O_DIRECT are available and are the real consumer levers. Page
cache can silently turn an SSD test into a RAM test; use O_DIRECT and device
sector counters for cold claims.

**Smallest proof:** check-cuda device parity, then a pinned async ring
microbenchmark with exact event times and result hashes; a 40 GB O_DIRECT
scratch read with device counters to expose the cache illusion; then synthetic
producer/copy/compute overlap with one token-boundary sync.

## Sequencing

1. Add missing codecs and fit at lower quant; prove real CUDA device parity.
2. Prove multi-token verify/rollback on SmolLM2; measure observed `E[N]`.
3. Prove batched decode scaling on SmolLM2; then design the serving shape.
4. Run the target oracle bank ceiling on exact activations before any router.
5. Only then implement the packed async data path and a dense target adapter.

Each step gets a pre-registered kill criterion. Real MoE expert caching remains
the strongest known path; it is the bar these levers must beat, not a reason to
stop.
