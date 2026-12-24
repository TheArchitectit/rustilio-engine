#!/usr/bin/env bash
# Opt-in Linux CPU benchmark for the pinned SmolLM2 CPU path.
#
# This is a process-level harness, not a phase profiler. Each sample is one
# full CLI invocation: process start, checkpoint digest verification, model
# load, prefill, 6 greedy decodes, detokenization and teardown. No internal
# prefill/decode split is claimed.
#
# Correctness comes first: the existing ignored integration test compares the
# generated token IDs against the independent oracle; every timed run must then
# reproduce the oracle text, token count and stop reason or the run is invalid.
#
# Usage:
#   scripts/bench-smollm2-cpu.sh /path/to/pinned-checkpoint [oracle.json]
#
# Env:
#   BENCH_THREADS  space-separated RAYON_NUM_THREADS values (default "1 4")
#   BENCH_RUNS     warm samples per thread value (default 5)
#   BENCH_OUT      new directory (default bench-results/smollm2-<UTC>)
#   PYTHON         oracle interpreter (default python3)
set -euo pipefail
if [[ "$#" -lt 1 || "$#" -gt 2 ]]; then
    printf 'usage: %s /path/to/pinned-checkpoint [oracle.json]\n' "$0" >&2
    exit 2
fi
checkpoint=$(cd -- "$1" && pwd -P)
oracle=${2:-${RUSTILIO_SMOLLM2_ORACLE:-}}
threads=${BENCH_THREADS:-1 4}
runs=${BENCH_RUNS:-5}
[[ "$runs" =~ ^[1-9][0-9]*$ ]] || { printf 'BENCH_RUNS must be a positive integer\n' >&2; exit 2; }
out=${BENCH_OUT:-bench-results/smollm2-$(date -u +%Y%m%dT%H%M%SZ)}
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ -e "$out" ]]; then
    printf 'output already exists: %s\n' "$out" >&2
    exit 2
fi
mkdir -p -- "$out"

# Pin the checkpoint bytes before any timing. This mirrors the loader/ oracle.
python3 - "$checkpoint" <<'PY'
import hashlib, sys
from pathlib import Path
pins = {
    'config.json': '8eb740e8bbe4cff95ea7b4588d17a2432deb16e8075bc5828ff7ba9be94d982a',
    'tokenizer.json': '9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c',
    'tokenizer_config.json': '4ec77d44f62efeb38d7e044a1db318f6a939438425312dfa333b8382dbad98df',
    'model.safetensors': '5af571cbf074e6d21a03528d2330792e532ca608f24ac70a143f6b369968ab8c',
}
root = Path(sys.argv[1])
for name, want in pins.items():
    h = hashlib.sha256()
    with (root / name).open('rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    got = h.hexdigest()
    if got != want:
        sys.exit(f'checkpoint mismatch: {name} {got}')
PY

if [[ -z "$oracle" ]]; then
    oracle=$out/oracle.json
    "$PYTHON" scripts/smollm2-oracle.py "$checkpoint" "$oracle"
fi
[[ -f "$oracle" ]] || { printf 'oracle missing: %s\n' "$oracle" >&2; exit 2; }
export RUSTILIO_SMOLLM2_DIR="$checkpoint" RUSTILIO_SMOLLM2_ORACLE="$oracle"
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1

prompt=$("$PYTHON" - "$oracle" <<'PY'
import json, sys
records = json.load(open(sys.argv[1]))
if not records:
    sys.exit('empty oracle')
r = records[0]
print(r['prompt'])
PY
)
limit=$("$PYTHON" - "$oracle" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))[0]['limit'])
PY
)
want_text=$("$PYTHON" - "$oracle" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))[0]['text'], end='')
PY
)
want_tokens=$("$PYTHON" - "$oracle" <<'PY'
import json, sys
print(len(json.load(open(sys.argv[1]))[0]['new']))
PY
)
want_stop=$("$PYTHON" - "$oracle" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))[0]['stop'])
PY
)

# Correctness precondition. This is the existing gate; it asserts the actual
# generated IDs, not just decoded text.
cargo test --release --locked --features smollm2 --test smollm2 \
    true_checkpoint_same_runtime_full_vocab_and_isolation \
    -- --ignored --exact --nocapture
cargo build --release --locked --features smollm2
binary=target/release/rustilio-engine

{
    printf 'uname\t%s\n' "$(uname -a)"
    printf 'cpu\t%s\n' "$(lscpu | sed -n 's/^Model name:[[:space:]]*//p' | head -1)"
    printf 'logical_cpus\t%s\n' "$(nproc)"
    printf 'mem_total_kb\t%s\n' "$(sed -n 's/^MemTotal:[[:space:]]*\([0-9]*\).*/\1/p' /proc/meminfo)"
    printf 'rustc\t%s\n' "$(rustc --version)"
    printf 'cargo\t%s\n' "$(cargo --version)"
    printf 'loadavg_at_start\t%s\n' "$(cat /proc/loadavg)"
    printf 'prompt\t%s\n' "$prompt"
    printf 'max_new\t%s\n' "$limit"
    printf 'checkpoint\t%s\n' "$checkpoint"
    printf 'checkpoint_model_sha256\t%s\n' "$(sha256sum "$checkpoint/model.safetensors" | cut -d' ' -f1)"
    printf 'oracle\t%s\n' "$oracle"
    printf 'oracle_python\t%s\n' "$("$PYTHON" -c 'import torch,transformers;print("torch",torch.__version__,"transformers",transformers.__version__)' 2>/dev/null || printf 'unknown')"
    printf 'cold_definition\tfirst process invocation per thread value; OS page cache is not dropped\n'
} > "$out/host.tsv"

printf 'threads\tsample\tphase\twall_ns\ttokens\tstop\tstdout_sha256\tstatus\n' > "$out/raw.tsv"
printf 'threads\tphase\tsamples\tmin_ms\tmedian_ms\tmax_ms\n' > "$out/summary.tsv"

for t in $threads; do
    [[ "$t" =~ ^[1-9][0-9]*$ ]] || { printf 'bad thread value: %s\n' "$t" >&2; exit 2; }
    first=1
    for ((i = 1; i <= runs + 1; i++)); do
        if ((first)); then phase=cold; first=0; else phase=warm; fi
        stdout=$out/stdout-t${t}-${phase}-${i}.txt
        stderr=$out/stderr-t${t}-${phase}-${i}.txt
        start=$(date +%s%N)
        set +e
        RAYON_NUM_THREADS=$t OPENBLAS_NUM_THREADS=$t "$binary" text cpu "$checkpoint" "$prompt" "$limit" \
            > "$stdout" 2> "$stderr"
        status=$?
        set -e
        end=$(date +%s%N)
        wall=$((end - start))
        [[ "$status" -eq 0 ]] || { printf 'run t=%s sample=%s failed (%s)\n' "$t" "$i" "$status" >&2; exit 1; }
        got_text=$(cat "$stdout")
        got_tokens=$(sed -n 's/.*tokens=\([0-9]*\).*/\1/p' "$stderr" | tail -1)
        got_stop=$(sed -n 's/.*stop=\([^ ]*\).*/\1/p' "$stderr" | tail -1)
        [[ "$got_text" == "$want_text" ]] \
            || { printf 'text mismatch t=%s sample=%s: %q\n' "$t" "$i" "$got_text" >&2; exit 1; }
        [[ "$got_tokens" == "$want_tokens" ]] \
            || { printf 'token-count mismatch t=%s sample=%s: %s != %s\n' "$t" "$i" "$got_tokens" "$want_tokens" >&2; exit 1; }
        [[ "$got_stop" == "$want_stop" ]] \
            || { printf 'stop mismatch t=%s sample=%s: %s != %s\n' "$t" "$i" "$got_stop" "$want_stop" >&2; exit 1; }
        printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
            "$t" "$i" "$phase" "$wall" "$got_tokens" "$got_stop" \
            "$(sha256sum "$stdout" | cut -d' ' -f1)" "$status" >> "$out/raw.tsv"
    done
done

python3 - "$out/raw.tsv" "$out/summary.tsv" <<'PY'
import csv, statistics, sys
rows = list(csv.DictReader(open(sys.argv[1]), delimiter='\t'))
out = csv.writer(open(sys.argv[2], 'a'), delimiter='\t', lineterminator='\n')
for t in dict.fromkeys(r['threads'] for r in rows):
    for phase in ('cold', 'warm'):
        ns = [int(r['wall_ns']) for r in rows if r['threads'] == t and r['phase'] == phase]
        if ns:
            out.writerow([t, phase, len(ns), min(ns) / 1e6, statistics.median(ns) / 1e6, max(ns) / 1e6])
PY

printf 'wrote %s\n' "$out"
