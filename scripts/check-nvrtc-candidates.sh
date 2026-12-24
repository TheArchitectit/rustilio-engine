#!/usr/bin/env bash
# Report-only NVRTC candidate inventory for a host without a GPU.
#
# Loads no device, installs or loads no driver module, restarts no service and
# compiles no kernel: it opens each candidate library and calls nvrtcVersion
# only. An optional first argument tees the report to a file.
#
# spec: nvrtc-sel-02, nvrtc-sel-04
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

if [ "$#" -gt 1 ]; then
  echo "usage: $0 [report-path]" >&2
  exit 64
fi

report=$(cargo run --locked --quiet --release --features cuda -- nvrtc-candidates)
printf '%s\n' "$report"

if [ "$#" -eq 1 ]; then
  printf '%s\n' "$report" >"$1"
fi
