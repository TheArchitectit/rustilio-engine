#!/usr/bin/env bash
# Proof Python: gguf==0.19.0 and numpy==2.2.6.
set -euo pipefail
if [[ $# -lt 6 || $# -gt 7 ]]; then
    printf 'Usage: %s coda18-proof coda19-proof coda20-proof coda21-proof coda22-proof output-directory [retained-coda23-proof]\n' "$0" >&2
    exit 2
fi
entry=$(realpath -- "$1")
a=$(realpath -- "$2")
b=$(realpath -- "$3")
c=$(realpath -- "$4")
prior=$(realpath -- "$5")
mkdir -p -- "$6"
output=$(realpath -- "$6")
for input in "$entry" "$a" "$b" "$c" "$prior"; do
    [[ "$input" != "$output" ]] || { printf 'Output must differ from every prior proof\n' >&2; exit 2; }
done
[[ -z "$(find "$output" -mindepth 1 -maxdepth 1 -print -quit)" ]] || { printf 'Output must be new or empty\n' >&2; exit 2; }
replay=()
if [[ $# == 7 ]]; then
    held=$(realpath -- "$7")
    [[ "$held" != "$output" ]] || { printf 'Output must differ from retained coda proof\n' >&2; exit 2; }
    replay=(--retained "$held")
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
"${PYTHON:-python3}" scripts/inkling2-coda23-oracle.py "$prior" "$output" "${replay[@]}"
RUSTILIO_INK2_CODA18_PROOF="$entry" RUSTILIO_INK2_CODA19_PROOF="$a" RUSTILIO_INK2_CODA20_PROOF="$b" RUSTILIO_INK2_CODA21_PROOF="$c" RUSTILIO_INK2_CODA22_PROOF="$prior" RUSTILIO_INK2_CODA23_PROOF="$output" cargo test --release --locked --features gguf --test inkling2_coda23 -- --ignored --nocapture
