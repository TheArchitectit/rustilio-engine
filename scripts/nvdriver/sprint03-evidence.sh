#!/usr/bin/env bash
# Sprint 03 — VFIO nvdriver evidence checklist and read-only verifier.
#
# Verifies the built module and firmware hashes and prints the evidence list.
# It never loads a module, installs firmware, or runs GPU work; the load step
# lives in openspec/changes/alternate-driver-support/sprints/03-vfio-nvdriver-experiment.md.
#
# Usage:
#   scripts/nvdriver/sprint03-evidence.sh --dry-run
#   scripts/nvdriver/sprint03-evidence.sh --run \
#       --nvdriver /tmp/nvdriver-src --module /tmp/nvdriver-src/nvidia_rs.ko \
#       --firmware /tmp/gp10x.fw --bdf 0000:01:00.0
set -euo pipefail

mode=dry
nvdriver=/tmp/nvdriver-src
module=""
firmware=""
bdf=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --dry-run) mode=dry ;;
        --run) mode=run ;;
        --nvdriver) nvdriver="${2:?--nvdriver needs a path}"; shift ;;
        --module) module="${2:?--module needs a path}"; shift ;;
        --firmware) firmware="${2:?--firmware needs a path}"; shift ;;
        --bdf) bdf="${2:?--bdf needs a PCI address}"; shift ;;
        -h | --help)
            sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "unknown argument: $1 (use --dry-run or --run)" >&2
            exit 2
            ;;
    esac
    shift
done
module="${module:-$nvdriver/nvidia_rs.ko}"
firmware="${firmware:-${FIRMWARE:-gp10x.fw}}"

echo "mode:     $mode"
echo "nvdriver: $nvdriver"
echo "module:   $module"
echo "firmware: $firmware"
echo "bdf:      ${bdf:-<unset>}"
echo "note:     read-only; no module load and no GPU work"

check() {
    echo
    echo "== $*"
    if [ "$mode" = run ]; then
        "$@"
    else
        echo "DRY: $*"
    fi
}

check test -d "$nvdriver"
check sh -c "git -C '$nvdriver' rev-parse HEAD"
check test -f "$module"
check sh -c "sha256sum '$module'"
check sh -c "modinfo '$module' 2>/dev/null | grep -E 'version|srcversion' || true"
check test -f "$firmware"
check sh -c "sha256sum '$firmware'"
if [ -n "$bdf" ]; then
    check sh -c "lspci -Dnns | grep -i '$bdf' || true"
    check sh -c "readlink -f /sys/bus/pci/devices/$bdf/iommu_group || true"
fi
check sh -c "lsmod | grep -E '^nvidia(_rs)?' || true"

cat <<'EOF'

Evidence to capture on the disposable guest (after the stock baseline and the
load step in the sprint brief):

  - full dmesg from before the load;
  - /proc/driver/nvidia/gpus/<bdf>/information and hwmon;
  - nvidia-smi -L and nvidia-smi -q;
  - modinfo version/sources and the module sha256 above;
  - the engine's check-cuda stdout/stderr and exit status;
  - the load parameters and the firmware sha256 above.

Acceptance is exit 0 with the exact line `CUDA parity PASS`, or a recorded
boundary. Stop at the first hang, Oops, Xid or DMAR: power-cycle the guest, not
the host.
EOF

if [ "$mode" = run ] && [ ! -f "$module" ]; then
    echo "FAIL: module not found at $module; build it in the nvdriver checkout first" >&2
    exit 3
fi
echo
if [ "$mode" = run ]; then
    echo "PASS: read-only evidence checks completed"
else
    echo "DRY-RUN complete; no module was loaded and no GPU work was performed"
fi
