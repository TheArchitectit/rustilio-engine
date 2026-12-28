> Historical only: `c82c1361f1205b29e785e840039473653795b25f` (`docs/qa/2026-12-24-smollm2-bench-v2.md`). Not current evidence, instructions or authorization.

# Benchmark harness v2 — raw samples, peak RSS, batch dimension, cache caveat

- **Queue item:** Wave 2 / 24, benchmark harness v2.
- **Outputs:** `tests/smollm2_bench.rs`, `scripts/bench-smollm2.sh`, this note.
- **Model:** `HuggingFaceTB/SmolLM2-135M-Instruct` at pinned revision
  `12fd25f77366fa6b3b4b768ec3050bf629380bac`, read from the local checkpoint
  `<local-checkpoint>`. No weight was downloaded and no
  device, driver, module or service was touched.
- **Build:** CPU-only release
  build, `RAYON_NUM_THREADS=4`.
- **Oracle:** local `rustilio-oracle` venv — Python 3.14.10, torch `2.9.0+cpu`,
  transformers `4.57.6`, tokenizers `0.22.2`. See the version note below.

## What v2 changes

Item 18 measured the batched decoder once per width and reported wall clock and
process peak RSS in prose. That is enough to prove batching works, not enough to
reuse. v2 is a harness, not another one-off:

| Item 18 | v2 |
| --- | --- |
| one observation per batch width | `RUSTILIO_BENCH_REPS` repetitions, default 5, every sample kept |
| timing in the test body | timings are samples with a pass condition that never reads them |
| peak RSS only, prose values | `VmHWM` plus end-of-sample `RssAnon`/`RssFile`/`RssShmem` in each sample |
| batch width implied by the loop | width, prefill columns, padding and `kv_bytes` in each sample |
| cache behaviour unstated | explicit cache caveat (below) and one-process-per-width mode for isolated peaks |

## Harness contract

`scripts/bench-smollm2.sh <checkpoint> [output-dir]`:

1. regenerates the independent FP32 Transformers oracle with
   `scripts/smollm2-oracle.py` (offline, full-prefix recomputation, no KV cache);
2. runs `tests/smollm2_bench.rs::bench_raw_samples_with_peak_rss_and_batch_dimension`,
   which first verifies exact token IDs for every width and only then starts the
   timing loop;
3. writes one JSON line per repetition per width, and prints a median/min/max
   table derived from those lines.

Knobs: `RUSTILIO_BENCH_REPS` (default 5), `RUSTILIO_BENCH_ISOLATED=1` (one
process per width, so a peak is not inherited from an earlier wider group),
`RUSTILIO_BENCH_BATCH` (one width), `RAYON_NUM_THREADS` (default 4, recorded in
every sample).

Three rules are enforced by the test, in this order:

1. **Oracle IDs first.** IDs, stop reason and decoded text are compared with
   `Runtime::generate_prepared` per row, and rows using an oracle prompt are
   compared with the oracle's own IDs, stop and text. The raw sample file is
   created only after that phase passes, so a red correctness gate cannot be
   reported next to timings.
2. **Timing is reported, never asserted.** The pass condition is ID equality;
   no duration can fail the test.
3. **Memory is labelled by what it measures.** `VmHWM` is the process peak RSS.
   `RssAnon`, `RssFile` and `RssShmem` are end-of-sample snapshots, not peaks.
   `kv_bytes` is the live batched KV cache from the engine.

Sample schema, one object per line:

```json
{"batch":4,"rep":0,"threads":4,"ms_load":356.787417,"rows":4,"columns":17,
 "steps":6,"padded":30,"kv_bytes":4055040,"ms_sequential":574.825397,
 "ms_batched":190.734271,"ratio":3.0137499,"vm_hwm_mib":808,
 "rss_anon_mib":558,"rss_file_mib":7,"rss_shmem_mib":0,"mem_ok":true}
```

`mem_ok=false` with zeroed memory fields is the non-Linux answer; no memory
number is invented.

## Correctness gate (oracle IDs first)

All five widths passed before any sample was written:

| B | Rows | IDs vs sequential | IDs/stop/text vs FP32 oracle | Verified |
| --- | --- | --- | --- | --- |
| 1 | 1 | exact | exact (1 oracle row) | yes |
| 2 | 2 | exact | exact (2 oracle rows) | yes |
| 4 | 4 | exact | exact (2 per prompt, duplicated rows) | yes |
| 8 | 8 | exact | exact | yes |
| 16 | 16 | exact | exact | yes |

Structural checks per width: `stats.rows` equals the group size, `steps` equals
the longest row, prefill `columns` equals the widest prompt, padding is present
for every multi-row group, and `kv_bytes > 0`. Each timed repetition re-checks
row IDs against the sequential baseline, so a sample from a divergent group is
rejected rather than averaged.

## Raw samples

Single-process run, 5 repetitions per width, 6 new tokens per row. These are the
raw per-repetition batched wall clocks in ms; the JSONL files stay on disk under
`target/bench-item24/raw.jsonl` (single process) and
`target/bench-item24-isolated/raw-b*.jsonl` (isolated).

| B | rep 0 | rep 1 | rep 2 | rep 3 | rep 4 | min / median / max |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 139.0 | 142.2 | 136.9 | 132.1 | 137.5 | 132.1 / 137.5 / 142.2 |
| 2 | 142.4 | 137.2 | 141.5 | 146.5 | 148.7 | 137.2 / 142.4 / 148.7 |
| 4 | 190.7 | 178.5 | 191.3 | 186.0 | 187.1 | 178.5 / 187.1 / 191.3 |
| 8 | 270.2 | 279.6 | 305.9 | 276.0 | 276.8 | 270.2 / 276.8 / 305.9 |
| 16 | 424.1 | 409.7 | 432.9 | 445.7 | 439.2 | 409.7 / 432.9 / 445.7 |

Spread inside one width is small (B=16: 8.8% from fastest to slowest) and the
width ordering is stable. The isolated mode re-ran the same 25 samples in five
fresh processes and moved medians by up to 5.8% (B=16: 432.9 → 458.0 ms) with
the same ordering. That process-to-process drift is exactly why these stay
samples: there is no repetition budget large enough to publish a throughput
number, and no confidence interval is claimed.

## Batch dimension

The batch dimension is structural, so these numbers are exact, not sampled:
prefill columns are the widest prompt, padding is the summed empty columns, and
`kv_bytes` is the live batched KV cache after the run (prefill columns plus the
six decode columns, all rows at the padded width).

| B | Rows | Prefill columns | Padding positions | Batched KV | KV without padding | Padded share |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 1 | 5 | 0 | 460,800 B (0.44 MiB) | 460,800 B | 0% |
| 2 | 2 | 13 | 8 | 1,658,880 B (1.58 MiB) | 1,290,240 B | 22.2% |
| 4 | 4 | 17 | 30 | 4,055,040 B (3.87 MiB) | 2,672,640 B | 34.1% |
| 8 | 8 | 17 | 74 | 8,110,080 B (7.73 MiB) | 4,700,160 B | 42.0% |
| 16 | 16 | 17 | 144 | 16,220,160 B (15.47 MiB) | 9,584,640 B | 40.9% |

Padding is pure overhead and grows with how uneven the group is; at B=16 the
group is three copies of the five mixed prompts plus one, so about 41% of the
batched KV is padded columns. Median sequential/batched ratio is 0.99, 1.99,
3.01, 4.05 and 5.26 for B = 1, 2, 4, 8, 16 in the single-process run.

## Peak RSS

Memory is read from `/proc/self/status` at three points: before load, after
load, and after each sample.

| Point | `VmHWM` | `RssAnon` | `RssFile` | `RssShmem` |
| --- | --- | --- | --- | --- |
| before load | 4 MiB | 3 MiB | 3 MiB | 0 |
| after load | 808 MiB | 546 MiB | 6 MiB | 0 |
| end of B=1 group | 808 MiB | 558 MiB | 7 MiB | 0 |
| end of B=16 group | 808 MiB | 558 MiB | 7 MiB | 0 |

The isolated one-process-per-width run reproduced the same peaks: 808–809 MiB
`VmHWM` for every width, so the value is not an artefact of ascending order in
one process. The peak is reached during load and prefill, not while the batched
KV cache grows: the largest cache (15.47 MiB at B=16) sits well inside an
800 MiB process and is invisible at MiB resolution against the 538 MiB of FP32
weights. **No memory reduction is claimed**; what v2 adds is the statement that
the batch state is measurable (exactly, from `kv_bytes`) while the process peak
at this model size is set by the weights.

## Cache caveat

1. **Weight bytes are anonymous resident memory, not file-backed.** `SmolLm2::load`
   reads each asset into a `Vec` and hands the buffer to the safetensors builder,
   so the ~538 MiB of prepared FP32 weights appear in `RssAnon` (546 MiB after
   load). `RssFile` stays at 6–7 MiB, which is the test binary and its mappings.
   A reader who assumes RSS is page cache would misread this table.
2. **Page cache affects load time only, and only before the read.** `ms_load` was
   351–362 ms in all eleven processes because the checkpoint was already in page
   cache. A cold read would be slower and would not change the resident split,
   because the bytes are copied into an anonymous buffer.
3. **No cold-cache measurement.** Reaching a cold state needs
   `posix_fadvise(DONTNEED)` on the checkpoint or `/proc/sys/vm/drop_caches`,
   i.e. host system state outside this contract. That row is `NOT_RUN`; the
   blocker is "cold page cache requires dropping host caches", not a missing
   tool. All load and timing numbers here are warm-page-cache numbers.
4. **`VmHWM` is monotone inside a process.** It cannot be reset, so a
   single-process sweep reports inherited peaks. That is why the harness offers
   `RUSTILIO_BENCH_ISOLATED=1`; both modes are recorded and agree at this model
   size.
5. **`kv_bytes` is the batched cache, not a cache-reuse claim.** It counts
   padded columns and the post-prefill decode columns, and every repetition
   builds a fresh graph from scratch. There is no paged KV, no prefix reuse, no
   cross-request sharing, and nothing here says the OS cache is helping the
   decoder.

## Gates

- `cargo fmt --all -- --check`: pass.
- `cargo test --locked`: pass.
- `cargo test --locked --all-features`: pass, includes the two non-ignored
  schema/memory checks in `tests/smollm2_bench.rs`.
- `cargo clippy --locked --all-targets --all-features -- -D warnings
  -A clippy::needless_range_loop`: pass.
- `cargo build --locked --release --all-features`: pass.
- `openspec validate --all --strict`: pass.
- Harness, single process, 25 raw samples: pass, exact IDs before timing.
- Harness, isolated processes, 25 raw samples: pass, exact IDs before timing.
- DevGate scanners: `NOT_RUN` — `.devgate/` is absent on this host.
- Cold-cache load: `NOT_RUN` — requires dropping host page caches.
- Hardware/driver/service/GPU: not touched.

## Limits and not claimed

- No CUDA or device result, no driver or module step, no service, no GPU work.
- No target model (Qwen 27B, Glimmer) and no quantized weights; one 135M FP32
  CPU checkpoint with a 6-token greedy run is the whole measurement.
- No throughput, latency SLO or regression budget. Timings are samples with
  visible spread; a rerun in fresh processes moved medians by up to 5.8%.
- No memory saving, no allocator or graph-reuse claim; only the labelled
  measurements above.
- No oracle re-pin: the local venv carries torch `2.9.0+cpu` while
  `docs/smollm2.md` pins `2.8.0+cpu` for the independent oracle gate. The IDs
  matched the reference at both widths used, and this is the same local venv the
  item 17 and 18 runs used, but the version differs from the pinned one and is
  recorded here rather than hidden.

## Reproduce

```sh
PYTHON="$HOME/.venvs/rustilio-oracle/bin/python" \
  RUSTILIO_BENCH_REPS=5 RAYON_NUM_THREADS=4 \
  scripts/bench-smollm2.sh "$HOME/rustilio-models/smollm2-135m" target/bench-item24

PYTHON="$HOME/.venvs/rustilio-oracle/bin/python" \
  RUSTILIO_BENCH_REPS=5 RUSTILIO_BENCH_ISOLATED=1 RAYON_NUM_THREADS=4 \
  scripts/bench-smollm2.sh "$HOME/rustilio-models/smollm2-135m" target/bench-item24-isolated
```
