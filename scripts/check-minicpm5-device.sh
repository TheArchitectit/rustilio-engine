#!/usr/bin/env bash
# spec: minicpm5-packed-moe-03
# Opt-in device proof: one MiniCPM5 cell against the independent oracle.
#
# The oracle reads the pinned pack with its own reader and emits the case file;
# the device test then runs the same named grid on the selected cell and prints
# the measured agreement. Neither step runs in the default suite.
#
# The cell is a *visible* ordinal, not a physical slot. `Cuda::new(N)` asks the
# driver for device N of the list CUDA_VISIBLE_DEVICES exposes, so with exactly
# one visible card the only legal cell is 0 whatever that card's slot is:
# CUDA_VISIBLE_DEVICES=1 pairs with cell 0. That pairing has already cost one
# run, so this script refuses the pair that reads right and is not.
set -euo pipefail
if [[ "$#" != 1 ]]; then
  printf 'usage: %s <device-cell>\n' "$0" >&2
  printf '  <device-cell> is a visible ordinal: one card means cell 0\n' >&2
  exit 2
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

pack=${RUSTILIO_MINICPM5_MODEL:?set RUSTILIO_MINICPM5_MODEL to the pinned 9.1 GB pack}
cell=$1
visible=${CUDA_VISIBLE_DEVICES-}
case $visible in
  '' | *[!0123456789,]*) ;; # unset or a list: the driver decides, nothing to pin
  *)
    if [[ -z ${visible//[,]/} || $visible != *,* ]]; then
      [[ $cell == 0 ]] || {
        printf 'refused: one visible card means cell 0; got cell %s with CUDA_VISIBLE_DEVICES=%s\n' \
          "$cell" "$visible" >&2
        exit 2
      }
    fi
    ;;
esac
printf 'run: cell %s, CUDA_VISIBLE_DEVICES=%s\n' "$cell" "${visible:-<unset>}"

"${PYTHON:-python3}" scripts/minicpm5-device-oracle.py "$pack" "$(dirname -- "$pack")/oracle.json"

RUSTILIO_MINICPM5_CELL="$cell" \
  cargo test --release --locked --features gguf,cuda --test minicpm5_device \
  real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device -- --ignored --nocapture
