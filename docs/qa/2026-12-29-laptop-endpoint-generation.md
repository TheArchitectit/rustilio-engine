# Laptop endpoint generation — CUDA chat on the GA107M early-testing cell

**Date:** 2026-12-29 (all times in this note are UTC)
**Engine head:** the measurement record lands at the head this branch was cut
from; the engine binary under test is identified by its own SHA-256 below
**Cell class:** the GA107M early-testing cell of O-REV-11, run directly on the
laptop that owns the GPU
**Sprint:** P5.1a and P6.1 operational read on the local chat endpoint

> **Read this first.** This is a throughput and output-quality read from the
> early-testing cell. It is not the 16 GiB Ada product-qualification cell, it
> does not qualify the stock driver arm, and it does not clear D-LI-07. One
> device, one model, three requests per run.

Sanitized tracked record. No host name, user name, personal path, address,
serial, UUID or hardware topology is reproduced here.

## What ran

The engine served the pinned Qwen3.8 2B Q6_K artifact over its local chat
endpoint on the laptop's GPU and answered three requests with greedy decoding.
Every weight matvec streamed the artifact from the file; the artifact is not
resident on the device.

| Item | Value |
| --- | --- |
| Engine binary SHA-256, run 009 | `0562a90bff1d82d65ab450625d40390f2b1340487e2dc1ce04f7701b25634e18` (ceiling 32) |
| Engine binary SHA-256, run 010 | `fc190f07fda378907845fa08db841f847305f6eb98e1f6a5dd282a11cfcff0c7` (ceiling 96) |
| Artifact | Qwen3.8-2B-Q6_K, 1606323584 bytes, whole-file SHA-256 `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df` |
| Context | 1024 tokens |
| KV cache | Q4_0, 32-value blocks with FP16 scales |
| Runtime library | NVRTC 13.5 (the runtime compiles the kernels at start) |
| Parity gate before serving | `CUDA parity PASS (atol=0.00001, rtol=0.00001)` on the 257-wide matvec, resident activation and prepared-logit cases |

## Results

`measured`. Three requests per run, one after another over the same server.
Seconds are the client's wall clock for the whole request; the engine does not
report prefill and decode separately, so the per-token figure is total seconds
divided by completion tokens, not a decode-only rate.

| Run | Completion ceiling | Request | Prompt tokens | Completion tokens | Seconds | Seconds per token | finish_reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 009 | 32 | acceptance | 30 | 3 | 234.518 | 78.173 | `stop` |
| 009 | 32 | explain | 43 | 32 | 599.272 | 18.727 | `length` |
| 009 | 32 | primes | 41 | 32 | 556.542 | 17.392 | `length` |
| 010 | 96 | acceptance | 30 | 3 | 236.292 | 78.764 | `stop` |
| 010 | 96 | explain | 43 | 32 | 565.388 | 17.668 | `length` |
| 010 | 96 | primes | 41 | 32 | 551.969 | 17.249 | `length` |

## Output

The acceptance request was asked to reply with exactly `CUDA endpoint ready`
and returned exactly that: three completion tokens, `stop`.

The explain request, asked in three short paragraphs why a CPU-only path is
slower than a GPU for matrix multiplication, returned:

```text
## Why CPU-Only Paths Are Slower Than GPU Paths for Matrix Multiplication

**1. Parallelism and Data Parallelism**

The GPU is designed
```

It stopped at the 32-token budget mid-sentence, on the first paragraph, which
is the reason the shared ceiling was raised to 96 before the next run.

The primes request returned the twelve primes exactly, one per line, from 2 to
37, and then stopped at the budget before the sentence that would have said how
many it listed:

```text
2
3
5
7
11
13
17
19
23
29
31
37
```

Nothing in the twelve numbers is wrong; the clip removed only the closing
sentence.

Run 010 repeated the three requests on the engine binary with the 96-token
server ceiling and returned the same answers: the acceptance request stopped on
its own, and the explain and primes requests again ended at `length` after 32
tokens, because each request still asked for 32. The clip in both runs is the
request's own budget, not the server ceiling.

## What this does not show

- `NOT_RUN`: decode-only rate, prefill rate and time to first token. The client
  measures the whole request and the engine reports no split.
- `NOT_RUN`: warm and cold cells. The run is one sequential pass over one
  server start; the page cache was not dropped and the artifact was not
  primed.
- `NOT_RUN`: multi-request concurrency, any other model, any context past 1024.
- Output quality is one short answer read by the window owner, not a scored
  comparison. A coherent first paragraph is not a quality claim.

## Open thread

A run whose requests ask for more than 32 tokens is the named next step, so the
answers can reach their own stop; the run that carries it records here and is
quoted in the README note for the release that includes it.
