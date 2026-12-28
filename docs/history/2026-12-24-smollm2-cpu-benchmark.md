> Historical only: `70a7a78a3629cf75b69acdbb1d83a9d4b1caa8da` (`docs/qa/2026-12-24-smollm2-cpu-benchmark.md`). Not current evidence, instructions or authorization.

# SmolLM2 CPU benchmark — first validated run

**Date:** 2026-12-24 UTC
**Harness:** `scripts/bench-smollm2-cpu.sh` at commit `1fd02f8`
**Checkpoint:** pinned `HuggingFaceTB/SmolLM2-135M-Instruct` revision,
`model.safetensors` SHA-256 `5af571cb…968ab8c`
**Prompt:** `The capital of France is`, 6 new tokens
**Oracle:** independent eager FP32 Transformers, torch `2.9.0+cpu`,
transformers `4.57.6` (2.8.0+cpu is no longer published on the CPU index)

## Correctness first

The ignored `true_checkpoint_same_runtime_full_vocab_and_isolation` test ran
against the generated oracle and passed: 1 passed, 1 ignored, exact token IDs,
text and stop. Every timed invocation then reproduced:

- text hash `592ed53b…c6859e`
- tokens `6`
- stop `TokenLimit`

## Environment (recorded by the harness)

| | |
| --- | --- |
| rustc/cargo | 1.97.1 |
| Load average at start | 8.44 4.95 4.50 |
| Thread control | `RAYON_NUM_THREADS` + `OPENBLAS_NUM_THREADS` |

## Raw samples (wall, full process)

| Threads | Phase | Sample | ms |
| ---: | --- | ---: | ---: |
| 1 | cold | 1 | 563.75 |
| 1 | warm | 2 | 571.56 |
| 1 | warm | 3 | 601.45 |
| 1 | warm | 4 | 571.51 |
| 4 | cold | 1 | 569.03 |
| 4 | warm | 2 | 561.93 |
| 4 | warm | 3 | 556.27 |
| 4 | warm | 4 | 544.51 |

## Summary (descriptive only)

| Threads | Phase | n | min ms | median ms | max ms |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | cold | 1 | 563.75 | 563.75 | 563.75 |
| 1 | warm | 3 | 571.51 | 571.56 | 601.45 |
| 4 | cold | 1 | 569.03 | 569.03 | 569.03 |
| 4 | warm | 3 | 544.51 | 556.27 | 561.93 |

## Limits

Time includes process start, checkpoint SHA-256 verification, model load,
prefill, six decodes, detokenization and teardown. No phase breakdown is
claimed. The OS page cache was not dropped, so “cold” means first process
invocation only. This is one host under load, not a cross-machine or product
performance claim, and the 4-thread and 1-thread samples overlap.
