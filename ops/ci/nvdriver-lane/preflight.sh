#!/usr/bin/env bash
# Inspect-only host preflight for the nvdriver acceptance lane.
#
# spec: drv-lane-01, drv-lane-02
#
# Read-only by construction. The script reads /proc, /sys and /dev and, when no
# --dmesg-file is given, runs `dmesg`. It writes no file, installs nothing,
# builds or loads no module, unloads nothing, and starts or stops no service.
# A failing check is a blocked NOT_RUN for the owner, never something this
# script repairs: the lane runs only on a pre-provisioned host.
#
# The check list mirrors docs/research/alternate-driver-support/
# 04-ci-runner-infra.md 3.7 items 1-5 and 8. Items 6 (a CUDA probe) and 7
# (recording hwmon) are deliberately absent: 6 is device work, and 7 is an
# owner-recorded observation, not a read-only gate.
#
# Exit codes, fail closed; the first failing check decides the code:
#   0   all checks pass
#  10   nvidia_rs is not loaded
#  11   a stock nvidia module is loaded as well
#  12   /sys/module/nvidia{,_uvm}/initstate is not `live`
#  13   /proc/driver/nvidia/version is missing, off-pin or not the nvdriver
#       banner
#  14   a device node is missing, or is not a character device
#  15   the kernel log has a stop condition, or could not be read
#  64   usage error
#
# Fixture mode exists for the repository test tests/nvdriver_lane_preflight.rs:
# --root reads a prepared directory tree and --node-mode present relaxes the
# character-device test, because an unprivileged test cannot create device
# nodes (CAP_MKNOD). Never use `present` for a lane decision.

set -euo pipefail

root=""
dry_run=0
node_mode="char"
dmesg_file=""
expect_pin="580."

usage() {
  printf 'usage: %s [--dry-run] [--root DIR] [--node-mode char|present]\n' "$0" >&2
  printf '          [--dmesg-file FILE] [--expect-pin PREFIX]\n' >&2
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run) dry_run=1 ;;
    --root)
      [ "$#" -ge 2 ] || { usage; exit 64; }
      root=${2%/}
      shift
      ;;
    --node-mode)
      [ "$#" -ge 2 ] || { usage; exit 64; }
      node_mode=$2
      shift
      ;;
    --dmesg-file)
      [ "$#" -ge 2 ] || { usage; exit 64; }
      dmesg_file=$2
      shift
      ;;
    --expect-pin)
      [ "$#" -ge 2 ] || { usage; exit 64; }
      expect_pin=$2
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage
      exit 64
      ;;
  esac
  shift
done

case "$node_mode" in
  char | present) ;;
  *)
    printf 'preflight: unknown --node-mode %s (char|present)\n' "$node_mode" >&2
    exit 64
    ;;
esac

if [ -z "$expect_pin" ]; then
  printf 'preflight: --expect-pin must not be empty\n' >&2
  exit 64
fi

origin=${root:-}

# The plan and the dry run are the same text, so a dry run cannot describe a
# different set of checks than the run performs.
plan() {
  printf 'preflight plan: 6 checks; read-only; nothing installed, loaded or restarted\n'
  printf '  C1 module-present  %s/proc/modules lists nvidia_rs              fail 10\n' "$origin"
  printf '  C2 stock-absent    %s/proc/modules lists no stock nvidia module  fail 11\n' "$origin"
  printf '  C3 module-live     %s/sys/module/{nvidia,nvidia_uvm}/initstate    fail 12\n' "$origin"
  printf '  C4 version-banner  %s/proc/driver/nvidia/version (pin %s)        fail 13\n' "$origin" "$expect_pin"
  printf '  C5 device-nodes    %s/dev/{nvidiactl,nvidia0,nvidia-uvm} (%s)  fail 14\n' "$origin" "$node_mode"
  if [ -n "$dmesg_file" ]; then
    printf '  C6 kernel-log      %s (no oops, Xid, DMA-retained, GSP stop)  fail 15\n' "$dmesg_file"
  else
    printf '  C6 kernel-log      dmesg output (same stop conditions)          fail 15\n'
  fi
}

if [ "$dry_run" -eq 1 ]; then
  plan
  printf 'preflight: DRY RUN OK, 0 checks executed, nothing read\n'
  exit 0
fi

rc=0
line() {
  printf '%-4s %-3s %s\n' "$1" "$2" "$3"
}
ok() {
  line PASS "$1" "$2"
}
fail() {
  line FAIL "$1" "$3"
  printf 'preflight: %s: %s (exit %s)\n' "$1" "$3" "$2" >&2
  if [ "$rc" -eq 0 ]; then
    rc=$2
  fi
}

# C1: the nvdriver module owns the card.
modules="${root}/proc/modules"
if [ -r "$modules" ] && grep -q '^nvidia_rs ' "$modules"; then
  ok C1 "nvidia_rs is loaded"
else
  fail C1 10 "nvidia_rs is not loaded (${modules})"
fi

# C2: no stock module is loaded alongside it.
if [ -r "$modules" ] && grep -qE '^nvidia(_uvm|_modeset|_drm)? ' "$modules"; then
  stock=$(awk '{print $1}' "$modules" | grep -xE 'nvidia|nvidia_uvm|nvidia_modeset|nvidia_drm' | sort -u | paste -sd, -)
  fail C2 11 "stock driver module(s) also loaded: ${stock}"
else
  ok C2 "no stock nvidia module is loaded"
fi

# C3: both sysfs module entries report a live state.
states=""
live=1
for mod in nvidia nvidia_uvm; do
  entry="${root}/sys/module/${mod}/initstate"
  state="absent"
  if [ -r "$entry" ]; then
    state=$(tr -d '\n' <"$entry")
  fi
  states="${states}${mod}=${state} "
  if [ "$state" != "live" ]; then
    live=0
  fi
done
if [ "$live" -eq 1 ]; then
  ok C3 "${states}"
else
  fail C3 12 "initstate not live: ${states}"
fi

# C4: the version banner names the pinned release and the clean-room marker.
version_file="${root}/proc/driver/nvidia/version"
if [ ! -r "$version_file" ]; then
  fail C4 13 "missing ${version_file}"
else
  banner=$(head -n 1 "$version_file")
  if ! printf '%s' "$banner" | grep -qF 'nvdriver clean-room Rust'; then
    fail C4 13 "banner has no nvdriver marker: ${banner}"
  elif ! printf '%s' "$banner" | grep -qF -- "$expect_pin"; then
    fail C4 13 "banner is off-pin, expected ${expect_pin}: ${banner}"
  else
    ok C4 "$banner"
  fi
fi

# C5: the three device nodes are visible (and, on a host, are char devices).
missing=""
for node in nvidiactl nvidia0 nvidia-uvm; do
  path="${root}/dev/${node}"
  if [ "$node_mode" = "char" ]; then
    if [ ! -c "$path" ]; then
      missing="${missing} /dev/${node}"
    fi
  else
    if [ ! -e "$path" ]; then
      missing="${missing} /dev/${node}"
    fi
  fi
done
if [ -z "$missing" ]; then
  ok C5 "visible: /dev/nvidiactl /dev/nvidia0 /dev/nvidia-uvm (${node_mode})"
else
  fail C5 14 "missing device node(s):${missing} (${node_mode})"
fi

# C6: no stop condition in the kernel log.
reported=0
if [ -n "$dmesg_file" ]; then
  if [ -r "$dmesg_file" ]; then
    log_text=$(cat -- "$dmesg_file")
  else
    fail C6 15 "kernel log ${dmesg_file} is unreadable"
    reported=1
  fi
else
  if log_text=$(dmesg 2>/dev/null); then
    :
  else
    fail C6 15 "dmesg is unreadable here; pass --dmesg-file or read it as the owner"
    reported=1
  fi
fi
if [ "$reported" -eq 0 ]; then
  hits=$(printf '%s\n' "$log_text" | grep -oiE 'Oops|Xid|Devinit DMA retained|GSP-RM not confirmed' | sort -u | paste -sd, -) || true
  if [ -n "$hits" ]; then
    fail C6 15 "kernel log stop condition(s): ${hits}"
  elif [ -z "$log_text" ]; then
    fail C6 15 "kernel log is empty; not a clean pass"
  else
    ok C6 "no oops, Xid, DMA-retained or GSP stop condition"
  fi
fi

if [ "$rc" -eq 0 ]; then
  printf 'preflight: PASS, 6 checks on %s\n' "${origin:-/}"
else
  printf 'preflight: BLOCKED (exit %s) - record NOT_RUN, do not install or load anything\n' "$rc" >&2
fi
exit "$rc"
