#!/usr/bin/env bash
# spec: minicpm5-packed-moe-03
# Opt-in device proof: one MiniCPM5 cell against the independent oracle.
#
# The oracle reads the pinned pack with its own reader and emits the case file;
# the device test then runs the same named grid on the selected cell and prints
# the measured agreement. Neither step runs in the default suite.
set -euo pipefail
if [[ "$#" != 1 ]]; then
  printf 'usage: %s <device-cell>\n' "$0" >&2
  exit 2
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

pack=${RUSTILIO_MINICPM5_MODEL:?set RUSTILIO_MINICPM5_MODEL to the pinned 9.1 GB pack}
cell=$1

"${PYTHON:-python3}" scripts/minicpm5-device-oracle.py "$pack" "$(dirname -- "$pack")/oracle.json"

RUSTILIO_MINICPM5_CELL="$cell" \
  cargo test --release --locked --features gguf,cuda --test minicpm5_device \
  real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device -- --ignored --nocapture
