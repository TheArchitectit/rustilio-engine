> Historical only: `c82c1361f1205b29e785e840039473653795b25f` (`docs/qa/2026-12-24-smollm2-batching.md`). Not current evidence, instructions or authorization.

# Batched SmolLM2 decode — CPU, exact per-session IDs

- **Queue item:** Wave 2 / 18, batched SmolLM2 decode with `B in {1,2,4,8,16}`.
- **Model:** `HuggingFaceTB/SmolLM2-135M-Instruct` at the pinned revision
  `12fd25f77366fa6b3b4b768ec3050bf629380bac`, read in place from the local
  checkpoint. No weight was downloaded, no device, driver, module or service was
  touched. 30 layers, 9 heads, 3 KV heads, head size 64, context 1024.
- **Code:** `src/smollm2/batch.rs`, opt-in test `tests/smollm2_batching.rs`,
  runner `scripts/check-smollm2-batching.sh`.

## What batching means here

`SmolLm2::generate_batched(&[prompt], max_new)` carries several independent
requests through one forward pass per step and returns one `Generation` per row.
Rows may have different prompt lengths:

- Each row is **left-padded** to the widest row and its KV cache is kept at that
  padded width for the whole run.
- **Rotary positions count real tokens only**, so the first real token of a
  padded row sits at position 0, not at its padded column. Each row's angles are
  gathered per row into a `(rows, columns, head/2)` table before `rope`.
- The **attention mask** hides padded columns from real queries, and every
  padding query is left with one visible column. That last part matters: an
  all-masked row would make softmax produce NaN, and NaN in a padded KV slot
  would survive a later `-inf` mask instead of disappearing.
- Rows keep the shared runtime's rules exactly: validation, the context-limit
  check before the token check, EOS never emitted, no work after the token
  limit. A prompt that already fills the context is settled without any model
  work and never enters the group.
- The group is **fixed width**: a row that stops early keeps receiving a filler
  token until the last row stops, and those positions are discarded. That cost
  is reported, not hidden.

## Gate: exact per-session IDs

`scripts/check-smollm2-batching.sh` regenerates the independent FP32 Transformers
oracle, then runs the batched test once per batch size and the stop-priority
test. Both pass:

| B | Rows | Prefill columns | Padding positions | Forwards | IDs / stop / text vs sequential | Oracle rows |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 1 | 5 | 0 | 6 | exact | 1 of 2 |
| 2 | 2 | 13 | 8 | 6 | exact | 2 of 2 |
| 4 | 4 | 17 | 30 | 6 | exact | 2 of 2 |
| 8 | 8 | 17 | 74 | 6 | exact | 2 of 2 |
| 16 | 16 | 17 | 144 | 6 | exact | 2 of 2 |

Each row was compared with `Runtime::generate_prepared` on the same prompt and
limit: token IDs, stop reason and decoded text equal. Rows that use one of the
two oracle prompts (and the oracle's own limit of 6 new tokens) were additionally
compared with the independent FP32 reference: IDs, stop and text equal, so the
batch is not only agreeing with this crate's own greedy loop.

The stop-priority test uses a prompt of `max_context - 2` tokens in a group with
a short prompt and a prompt that already fills the context. The long row stops
with `ContextLimit` after 2 tokens while the short row still reaches
`TokenLimit` after 6, the full-context row returns no tokens and does no model
work, and the two decode rows still match the sequential runtime.

The negative cases fail closed before any model work: an empty group, more than
`MAX_BATCH = 16` rows, an empty prompt, a token outside the vocabulary and a
prompt longer than the context all return `Error::Request`.

## Memory

Batched KV after the run is
`rows × 2 × 30 layers × 3 KV heads × (prefill columns + decode steps) × 64 × 4
bytes`, measured on the live cache at the end of the run (so it includes the
five decode columns that follow the prefill):

| B | Final columns | Batched KV | KV without padding |
| --- | --- | --- | --- |
| 1 | 10 | 460,800 B (0.44 MiB) | 460,800 B |
| 2 | 18 | 1,658,880 B (1.58 MiB) | 1,290,240 B |
| 4 | 22 | 4,055,040 B (3.87 MiB) | 2,672,640 B |
| 8 | 22 | 8,110,080 B (7.73 MiB) | 4,700,160 B |
| 16 | 22 | 16,220,160 B (15.47 MiB) | 9,584,640 B |

Padding is pure overhead and grows with how uneven the group is: at B=16 the
group is three copies of the five mixed prompts plus one, so about 41% of the
batched KV is padded columns (34% at B=4, 42% at B=8). Process peak RSS was
808–809 MiB for every batch size, dominated by the FP32 weights (about 538 MiB)
and the tokenizer, so this experiment does not separate weight residency from
batch state. No memory reduction is claimed.

## Timing (reported separately from the gate)

Wall clock for the whole group, one run per size, on the same CPU host with
`RAYON_NUM_THREADS=4`, 6 new tokens per row, release build. "Sequential" is the
same requests run one after another through `Runtime::generate_prepared`.

| B | Sequential | Batched | Ratio |
| --- | --- | --- | --- |
| 1 | 143.7 ms | 138.0 ms | 1.04× |
| 2 | 317.3 ms | 162.9 ms | 1.95× |
| 4 | 559.0 ms | 178.9 ms | 3.12× |
| 8 | 1120.0 ms | 268.0 ms | 4.18× |
| 16 | 2256.2 ms | 444.0 ms | 5.08× |

These are single observations on one host with one 135M checkpoint, a short
generation and a low thread count; the batched path amortises the per-token
weight pass over the rows, which is where the ratio comes from. A repeat of the
same gate moved individual rows by up to about 15% with the same ordering, which
is why nothing here is a throughput claim: there is no repetition budget, no
confidence interval, no larger model and no GPU number. The stop-priority run
(1022 prefill columns, 2 rows) took 4.7 s and is not part of the table.

## Limits of this experiment

- Fixed-width batching only: no continuous batching, no row admission or
  eviction, no paged or shared KV cache.
- A finished row still advances filler positions until the last row stops, so a
  very uneven group wastes both compute and KV columns.
- Padding costs quadratic attention prefill on the padded width, which is why
  the stop-priority check is one deliberate run rather than part of every size.
- Greedy decoding only; no sampling, no beam, no speculative drafts inside a
  batch (item 17's verifier is single-request).
- CPU only. Nothing here is a CUDA, driver or device result, and no hardware
  step was needed or attempted.

## Not claimed

No target model (Qwen 27B, Glimmer), no quantized weights, no GPU kernel, no
concurrency or latency SLO, and no change to `Runtime`, `ModelSession` or any
other model. `main` and `research/alternate-driver-support` are untouched.
