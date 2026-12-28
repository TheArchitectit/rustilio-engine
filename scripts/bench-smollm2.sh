#!/usr/bin/env bash
# Historical CPU test harness; use only with approved fixtures, inside scripts/rebuild.py.
: "${CARGO_TARGET_DIR:?run through scripts/rebuild.py}"
: "${RUST_COMMIT:?run through scripts/rebuild.py}"
# Benchmark harness v2 for the pinned SmolLM2 checkpoint.
#
# Order matters and is enforced here: the independent FP32 oracle is regenerated
# and exact IDs must match before a single timing sample is written. Timing is
# recorded, never asserted. Every repetition of every batch width becomes one
# raw JSON line with process peak RSS and the live batched KV size, so a reader
# sees the spread instead of one hand-picked number.
#
# CPU only: no network beyond the already-present venv, no device, no driver, no
# module, no service, no weight download. The checkpoint must already be local.
#
# env:
#   RUSTILIO_BENCH_REPS=5        repetitions per batch width
#   RUSTILIO_BENCH_ISOLATED=1    one process per batch width (isolated peak RSS)
#   RAYON_NUM_THREADS=4          recorded in every sample
#   PYTHON=...                   interpreter that owns the oracle venv
set -euo pipefail
if [[ "$#" -lt 1 || "$#" -gt 2 ]]; then
  printf 'usage: %s /path/to/pinned-checkpoint [output-dir]\n' "$0" >&2
  printf '       RUSTILIO_BENCH_ISOLATED=1 RUSTILIO_BENCH_REPS=5 %s <checkpoint> [out]\n' "$0" >&2
  exit 2
fi
checkpoint=$(cd -- "$1" && pwd -P)
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
out=${2:-target/bench-smollm2-$(date -u +%Y%m%dT%H%M%SZ)}
mkdir -p -- "$out"
out=$(cd -- "$out" && pwd -P)
if [[ -e "$out/oracle.json" ]]; then
  printf 'refusing to overwrite %s/oracle.json: use a fresh output directory\n' \
    "$out" >&2
  exit 2
fi
export RUSTILIO_SMOLLM2_DIR="$checkpoint" RUSTILIO_SMOLLM2_ORACLE="$out/oracle.json"
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-4} HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
export RUSTILIO_BENCH_REPS=${RUSTILIO_BENCH_REPS:-5}
python_bin=${PYTHON:-python3}
"$python_bin" - <<'PY' >"$out/environment.txt"
import sys
print("python", sys.version.split()[0])
import torch, transformers, tokenizers
print("torch", torch.__version__)
print("transformers", transformers.__version__)
print("tokenizers", tokenizers.__version__)
PY
cat -- "$out/environment.txt"
# Oracle IDs first: a failure here stops the run before any timing sample.
"$python_bin" scripts/smollm2-oracle.py "$checkpoint" "$RUSTILIO_SMOLLM2_ORACLE"
if [[ "${RUSTILIO_BENCH_ISOLATED:-0}" == 1 ]]; then
  for batch in 1 2 4 8 16; do
    printf '== isolated batch %s ==\n' "$batch"
    RUSTILIO_BENCH_BATCH="$batch" RUSTILIO_BENCH_RAW="$out/raw-b$batch.jsonl" \
      cargo test --release --locked --features smollm2 --test smollm2_bench \
        -- --ignored --nocapture bench_raw_samples
  done
else
  RUSTILIO_BENCH_RAW="$out/raw.jsonl" \
    cargo test --release --locked --features smollm2 --test smollm2_bench \
      -- --ignored --nocapture bench_raw_samples
fi
"$python_bin" - "$out" <<'PY'
import json, pathlib, statistics, sys
out = pathlib.Path(sys.argv[1])
lines = []
for path in sorted(out.glob("raw*.jsonl")):
    lines.extend(json.loads(line) for line in path.read_text().splitlines() if line)
if not lines:
    sys.exit(f"no raw samples under {out}")
print(f"raw samples: {len(lines)} lines under {out}")
print("batch | n | rows | cols | padded | kv_bytes | ms min/median/max | ratio median | peak RSS MiB")
for batch in sorted({s['batch'] for s in lines}):
    rows = [s for s in lines if s['batch'] == batch]
    ms = [s['ms_batched'] for s in rows]
    ratio = [s['ratio'] for s in rows]
    head = rows[0]
    peak = max(s['vm_hwm_mib'] for s in rows)
    print(f"{batch:5d} | {len(rows)} | {head['rows']:4d} | {head['columns']:4d} | "
          f"{head['padded']:6d} | {head['kv_bytes']:8d} | "
          f"{min(ms):7.1f} {statistics.median(ms):7.1f} {max(ms):7.1f} | "
          f"{statistics.median(ratio):12.2f} | {peak}")
PY
