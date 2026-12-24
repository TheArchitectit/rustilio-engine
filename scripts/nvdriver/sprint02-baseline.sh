#!/usr/bin/env bash
# Sprint 02 — proprietary Pascal baseline harness.
#
# Records the host environment, runs the engine's own CUDA gate twice, and
# proves the forced-driver assertion fails closed. It installs nothing, loads
# nothing, and resets nothing.
#
# Usage (run from anywhere inside the repo):
#   scripts/nvdriver/sprint02-baseline.sh --dry-run   # default: print only
#   scripts/nvdriver/sprint02-baseline.sh --run       # execute on an approved host
#
# --run performs GPU work. Use it only on an approved host with spare capacity,
# and only after reading docs/research/alternate-driver-support/04-ci-runner-infra.md.
set -euo pipefail

mode=dry
for arg in "$@"; do
    case "$arg" in
        --dry-run) mode=dry ;;
        --run) mode=run ;;
        -h | --help)
            sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "unknown argument: $arg (use --dry-run or --run)" >&2
            exit 2
            ;;
    esac
done

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." || exit 2
OUT="${OUT:-/tmp/nvdriver-sprint02-$(date +%Y%m%dT%H%M%S)}"
mkdir -p "$OUT"

echo "mode:   $mode"
echo "output: $OUT"
echo "head:   $(git rev-parse HEAD)"
echo "note:   this harness never installs or loads a driver"

step() {
    echo
    echo "== $*"
    if [ "$mode" = run ]; then
        "$@" | tee -a "$OUT/environment.txt"
    else
        echo "DRY: $*"
    fi
}

step uname -a
step cat /proc/driver/nvidia/version
step nvidia-smi
step nvidia-smi --query-gpu=name,driver_version,compute_cap --format=csv,noheader
step sh -c "ldconfig -p | grep -E 'libcuda\\.so\\.1|libnvrtc\\.so\\.12'"
step git rev-parse HEAD

if [ "$mode" = run ] && ! command -v nvidia-smi >/dev/null 2>&1; then
    echo "FAIL: nvidia-smi is not on PATH; this is not a GPU host" >&2
    exit 3
fi

for round in 1 2; do
    echo
    echo "== check-cuda 0 (round $round)"
    if [ "$mode" = run ]; then
        set +e
        cargo run --locked --release --features cuda -- check-cuda 0 \
            2>&1 | tee "$OUT/baseline-$round.log"
        rc=${PIPESTATUS[0]}
        set -e
        echo "rc=$rc" | tee -a "$OUT/baseline-$round.log"
        if [ "$rc" -ne 0 ]; then
            echo "FAIL: baseline round $round exited $rc; stop the track" >&2
            exit 4
        fi
        if ! grep -q '^CUDA parity PASS ' "$OUT/baseline-$round.log"; then
            echo "FAIL: round $round printed no parity pass line; stop the track" >&2
            exit 5
        fi
    else
        echo "DRY: cargo run --locked --release --features cuda -- check-cuda 0"
    fi
done

echo
echo "== forced mismatch (RUSTILIO_CUDA_DRIVER=nvdriver)"
if [ "$mode" = run ]; then
    set +e
    RUSTILIO_CUDA_DRIVER=nvdriver \
        cargo run --locked --release --features cuda -- check-cuda 0 \
        2>&1 | tee "$OUT/forced-mismatch.log"
    rc=${PIPESTATUS[0]}
    set -e
    echo "rc=$rc" | tee -a "$OUT/forced-mismatch.log"
    if [ "$rc" -eq 0 ]; then
        echo "FAIL: a forced mismatch must fail closed, but exited 0" >&2
        exit 6
    fi
    if grep -q '^CUDA parity PASS ' "$OUT/forced-mismatch.log"; then
        echo "FAIL: a forced mismatch printed the parity pass line" >&2
        exit 7
    fi
else
    echo "DRY: RUSTILIO_CUDA_DRIVER=nvdriver cargo run ... check-cuda 0"
fi

echo
if [ "$mode" = run ]; then
    echo "PASS: baseline rounds passed and the forced mismatch failed closed"
    echo "Evidence: $OUT"
    echo "Next: write docs/qa/$(date +%Y-%m-%d)-pascal-proprietary-baseline.md with these results"
else
    echo "DRY-RUN complete; no GPU work was performed"
fi
