# Packed-kernel window — Qwen3.8 2B Q6_K on the GA107M early-testing cell

**Date:** 2026-12-29 (all times in this note are UTC)
**Engine head:** the head that carries the code changes; the server under test
was built from this branch at the release commit below the window
**Cell class:** the GA107M early-testing cell of O-REV-11, on the laptop that
owns the GPU, inside the cell's disposable guest (method B of
`openspec/changes/product-evidence/run-methods.md`)
**Sprint:** P4.1 packed operators in a real serving path, and the residency
row of P4 tier work

> **Read this first.** Every number below is client wall-clock time for whole
> `/v1/chat/completions` requests against the local endpoint. The engine has
> no batched prefill and no separate prefill timing, so a request is the
> decode loop stepped once per prompt token. A seconds-per-token figure is
> total seconds divided by generated tokens, not a decode-only rate.

Sanitized tracked record. No host name, user name, personal path, address,
serial, UUID or hardware topology is reproduced here.

## What ran

The engine served the pinned Qwen3.8 2B Q6_K artifact (1,606,323,584 bytes,
whole-file SHA-256 `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`)
over the local chat endpoint on the laptop's RTX 3050 Ti, Q4_0 KV, context
32768. Requests were driven from the desktop over the tailnet. Prompts are
repeated common English words so the token count is the only variable.

## What changed in the window

| Step | Change |
| --- | --- |
| Head residency | The tied head and the Q6_K projections are prepared and held device-resident; before, every Q6_K consumer ran the host decode path and re-read roughly 620 MiB of artifact per decoded token |
| CUDA Q6_K x Q8_K | The backend declares the capability and runs a real kernel instead of a host fallback |
| Coalesced packed layout | Packed weights are stored transposed, one warp reading one super-block, so reads are coalesced |
| Split-K | One chunk per super-block, weighted partial sums via `grid.y` and one `atomicAdd` per row |
| Fused Q4_0 attention | The Q4_0 cache is decoded inside the dot and the accumulate, four independent float accumulators |

A fifth change, one cache decode shared by the four query heads of a key
head, regressed deep-context rows (2048 words: 143.0 s against 118.7 s) and
was reverted before this record. Instruction-level parallelism in the
accumulator, not reuse of the decode, is what this scalar decoder needs.

## Results

`measured`. One request per row unless stated; each row ran to completion.

| Request | Before | After |
| --- | --- | --- |
| tiny prompt, 1 token | — | 0.90 s |
| tiny prompt, 32 tokens | 45.8 s | 3.4 s |
| 64 words, 8 tokens | 6.8 s | 3.2 s |
| 512 words, 1 token | 47.3 s | 23.5 s |
| 512 words, 64 tokens | 51.5 s | 26.4 s |
| 2048 words, 1 token | 243 s | 116.3 s |

The "before" column is not one epoch: 45.8 s is the pre-window number for the 32-token row, while 6.8 / 47.3 / 51.5 / 243 s were measured after the head and layout steps and before the split-K and fused attention steps, which is why each row compares against the immediately preceding state rather than the original endpoint. The 2048-word row re-confirmed at 116-117 s after the regrouped-attention experiment was reverted.

The attribution splits the window's own before state:

| Depth | Mixer ms/token | FFN ms/token |
| --- | --- | --- |
| ~100 | 27.9 | 25.3 |
| ~800 | 37.0 | 25.3 |

The feed-forward term is flat in depth: the fixed per-token weight stream
dominates it, and after the split-K schedule those rows sit near the memory
floor (1.6 GB of Q6_K per token at the measured bandwidth is about 8.2 ms,
and the short-context slope is 8.2 ms/token). Deep-context decode remains
scalar attention scoring; it grows with stored positions because each one is
scored on the host.

## KV type A/B (config only, no code change)

| KV cache | 512 words, 64 tokens | 2048 words, 1 token |
| --- | --- | --- |
| Q4_0 (default) | 25.1 s | 116.3 s |
| Q8_0 | 26.2 s | 148.9 s |
| F16 | 29.9 s | 220.2 s |

The decode cost is per stored position, so it compounds with depth. Q4_0
stays the default; Q8_0 is the accuracy-conscious knob at about +28% on the
2048-word row.

## Output

The 32-token request at the earliest head returned
`Hi there! [U+1F44B] How can I help you today?`, and the deep rows returned ordinary
prose. That is a liveness read by the window owner, not a scored comparison.

## What this does not show

- `NOT_RUN`: batched prefill. The engine has none; the prefill slope is the
  decode loop per prompt token.
- `NOT_RUN`: decode-only rate, time to first token and streamed inter-token
  latency as separate figures.
- `NOT_RUN`: any model other than Qwen3.8 2B Q6_K, any context past 2048
  words, any second device.
- `NOT_RUN`: output-quality comparison against a reference beyond the CUDA
  parity fixtures and the two text reads above.
