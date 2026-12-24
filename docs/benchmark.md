# Opt-in Linux CPU benchmark: SmolLM2

`scripts/bench-smollm2-cpu.sh` measures the real pinned SmolLM2 CPU path. It is
opt-in, keeps raw samples, and does not invent a prefill/decode split.

## What a sample is

One sample is one full process invocation of:

```sh
target/release/rustilio-engine text cpu <checkpoint> 'The capital of France is' 6
```

That wall time includes process start, checkpoint digest verification, model
load, prefill, six greedy decodes, detokenization and teardown. The harness does
not report an internal prefill or per-token breakdown; the engine exposes no
such measurement boundary, and deriving one from total time would be invention.

## Correctness before timing

Before the first timed run the harness:

1. verifies all four checkpoint SHA-256 pins;
2. runs the existing ignored
   `true_checkpoint_same_runtime_full_vocab_and_isolation` test against the
   independent oracle, which asserts generated token IDs, logits, text and stop;
3. requires every timed run to reproduce the oracle text, token count and stop
   reason, otherwise the run is rejected.

A faster run that does not reproduce the oracle is not a benchmark result.

## Threads, cold and warm

- `BENCH_THREADS` sets `RAYON_NUM_THREADS` and `OPENBLAS_NUM_THREADS` per
  process (default `1 4`). This is a process-level setting, not CPU affinity.
- The first invocation per thread value is labelled `cold`, later invocations
  `warm`. The harness does **not** drop the OS page cache: on a host with enough
  free RAM the checkpoint is usually cached after the correctness step. "Cold"
  here means first process invocation, not verified uncached storage I/O. The
  label and the limitation are also written into `host.tsv`.
- Raw samples are retained in `raw.tsv`; `summary.tsv` reports min/median/max
  wall milliseconds. Those are descriptive sample statistics, not a performance
  claim or a comparison across machines.

## Run

```sh
python3 scripts/fetch-smollm2.py "$HOME/rustilio-models/smollm2-135m"
python3 -m venv "$HOME/.venvs/rustilio-oracle"
# The original oracle pin was torch 2.8.0+cpu. That wheel is no longer on the
# official CPU index; use the oldest available CPU wheel and record the actual
# versions. The oracle stays independent eager FP32, not a golden-output replay.
"$HOME/.venvs/rustilio-oracle/bin/pip" install --index-url https://download.pytorch.org/whl/cpu 'torch==2.9.0'
"$HOME/.venvs/rustilio-oracle/bin/pip" install 'transformers==4.57.6' 'numpy<3'

PYTHON="$HOME/.venvs/rustilio-oracle/bin/python" \
  bash scripts/bench-smollm2-cpu.sh "$HOME/rustilio-models/smollm2-135m"
```

Defaults: `BENCH_THREADS="1 4"`, `BENCH_RUNS=5` warm samples per thread value,
output under `bench-results/smollm2-<UTC>`. Reuse an existing oracle with the
second argument or `RUSTILIO_SMOLLM2_ORACLE`. The output directory must be new.

## What this does not establish

No CUDA, Qwen, Glimmer, Strata or production-serving comparison. No memory
benchmark, no long-context case, no chat template, no cross-host ranking. The
pinned checkpoint, prompt and revision are fixed so runs are comparable only
under the recorded hardware, thread and cache conditions.
