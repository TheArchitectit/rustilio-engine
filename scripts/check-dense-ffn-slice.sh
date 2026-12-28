#!/usr/bin/env bash
# Historical CPU test harness; use only with approved fixtures, inside scripts/rebuild.py.
: "${CARGO_TARGET_DIR:?run through scripts/rebuild.py}"
: "${RUST_COMMIT:?run through scripts/rebuild.py}"
# Layer-0 real FFN slice gate (dense targets), data-gated.
#
# Runs the opt-in layer-0 dense FFN gate against a range root that the caller
# supplies. This script never downloads, generates or fabricates a range set, and
# it never reports a pass without running the pinned gate.
#
# Range root contract (all paths inside the root, all digest-pinned):
#
#   manifest.tsv     eight tab-separated lines, header "# rustilio-dense-ffn-slice v1":
#                      target      <pinned target name>
#                      layer       0
#                      pack        <relative path>  <bytes>
#                      activation  <relative path>  <sha256>
#                      gate        <tensor> <codec> <rows> <cols> <first> <count> <offset> <nbytes> <sha256>
#                      up          <tensor> <codec> <rows> <cols> <first> <count> <offset> <nbytes> <sha256>
#                      down        <tensor> <codec> <rows> <cols> <first> <count> <offset> <nbytes> <sha256>
#                      oracle      <relative path>  <sha256>
#   activation.f32   little-endian f32, one vector of <hidden> values, no header
#   oracle.json      {"gate": [...], "up": [...], "act": [...], "out": [...]}
#   <pack>           the pack file the three byte ranges address
#
# The three tensors are the layer-0 FFN of the target named in the manifest:
# gate/up `[intermediate, hidden]` over the same intermediate row range, down
# `[hidden, intermediate]` over every hidden row. Ranges are whole 256-value
# banks on the intermediate axis. Codecs the gate can decode without a device:
# f32, q8_0, q4_k, q2_0; anything else is refused by name.
#
# The oracle is produced outside this repository (the reference implementation
# whose layer-0 FFN output the pack is supposed to reproduce). The gate compares
# at 1e-4 absolute and relative.
#
# Usage:
#   check-dense-ffn-slice.sh --root DIR
#   check-dense-ffn-slice.sh --root DIR --preflight
#   RUSTILIO_DENSE_FFN_SLICE=DIR check-dense-ffn-slice.sh
#
# Modes:
#   (default)    preflight, then run the pinned layer-0 FFN gate.
#   --preflight  validate the root layout only; never reports PASS.
#
# Exit codes:
#   0  gate passed (or preflight only reported OK)
#   1  range root invalid, or a gate failed
#   2  NOT_RUN: no range root was supplied (fail closed)
#   3  UNSUPPORTED: cargo is missing on this host
#
# Notes:
#   - No network access, no driver, no device, no model weights, no GPU work.
#   - A pack is read only at the three ranges the manifest pins, after each range
#     has been streamed through SHA-256.
set -euo pipefail

readonly SELF=${BASH_SOURCE[0]}
readonly TEST_NAME=execution::real_dense_layer_zero_ffn_slice_matches_the_supplied_oracle
readonly EXPECTED_PASSED="test result: ok. 1 passed; 0 failed"

usage() {
  sed -n '3,60p' "$SELF" | sed 's/^# \{0,1\}//'
}

die() {
  local code=$1
  shift
  printf '%s\n' "$*" >&2
  exit "$code"
}

root=${RUSTILIO_DENSE_FFN_SLICE:-}
preflight=0
while [[ "$#" -gt 0 ]]; do
  case $1 in
    --root)
      [[ "$#" -ge 2 ]] || die 1 "--root needs a directory"
      root=$2
      shift 2
      ;;
    --root=*)
      root=${1#--root=}
      shift
      ;;
    --preflight)
      preflight=1
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      die 1 "unknown argument: $1 (try --help)"
      ;;
  esac
done

if [[ -z "$root" ]]; then
  die 2 "NOT_RUN: no range root supplied. Pass --root DIR or set RUSTILIO_DENSE_FFN_SLICE=DIR.
The layer-0 dense FFN gate needs exact ranges (three pinned tensors), a pinned
activation and an externally produced oracle; none of those are on this host and
the gate will not fabricate them."
fi

[[ -d "$root" ]] || die 1 "range root is not a directory: $root"
[[ -f "$root/manifest.tsv" ]] || die 1 "range root has no manifest.tsv: $root"
[[ -r "$root/manifest.tsv" ]] || die 1 "manifest.tsv is not readable: $root/manifest.tsv"

first=$(head -n 1 "$root/manifest.tsv")
readonly HEADER='# rustilio-dense-ffn-slice v1'
[[ "$first" == "$HEADER" ]] ||
  die 1 "manifest.tsv header is not \"$HEADER\": got \"$first\""
lines=$(grep -c -v -e '^$' -e '^#' "$root/manifest.tsv" || true)
[[ "$lines" == 8 ]] ||
  die 1 "manifest.tsv has $lines data lines, expected 8 (target, layer, pack, activation, gate, up, down, oracle)"

if [[ "$preflight" == 1 ]]; then
  printf 'OK preflight: %s has a v1 manifest with 8 data lines\n' "$root"
  printf 'NOT_RUN: preflight only; the gate was not executed and no PASS is claimed\n'
  exit 0
fi

command -v cargo >/dev/null 2>&1 || die 3 "UNSUPPORTED: cargo is not on PATH"

cd -- "$(dirname -- "$SELF")/.."

set +e
output=$(RUSTILIO_DENSE_FFN_SLICE="$root" cargo test \
  --release --locked --features gguf --test dense_ffn_slice \
  -- --include-ignored --exact "$TEST_NAME" --nocapture 2>&1)
status=$?
set -e

printf '%s\n' "$output"
[[ "$status" == 0 ]] || die 1 "gate FAILED: cargo test exited $status"
[[ "$output" == *"$EXPECTED_PASSED"* ]] ||
  die 1 "gate FAILED: \"$EXPECTED_PASSED\" is not in the test output"
printf 'PASS: layer-0 dense FFN slice matched the supplied oracle\n'
