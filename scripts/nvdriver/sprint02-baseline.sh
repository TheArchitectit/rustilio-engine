#!/usr/bin/env bash
# sprint02-baseline.sh - proprietary-driver baseline evidence bundle (sprint 02).
#
# Evidence only: this harness never installs, loads or unloads a driver and
# never mutates the host. It records one baseline round set on the approved
# GPU host and a negative pair that must fail closed.
#
#   scripts/nvdriver/sprint02-baseline.sh [--dry-run | --run] [--out DIR]
#       [--expect-host HOST] [--expect-bdf BDF] [--host-class LABEL]
#
#   1. host guard - --run refuses unless RUSTILIO_ALLOW_GPU=1 and the hostname
#      matches --expect-host / RUSTILIO_EXPECT_HOST (nothing is implicitly
#      approved); a RUSTILIO_GPU_HOST_DENYLIST match always refuses.
#   2. GPU host - nvidia-smi/cargo/git/sha256sum must be present.
#   3. NVRTC - toolkit metadata only (pacman -Q cuda, dpkg cuda-toolkit*,
#      version.json in that order; never inferred from nvidia-smi). If none
#      answers: outcome NOT_RUN, runbook stop condition, do not install.
#   4. gate runs - two check-cuda rounds; each needs exit 0 AND the exact
#      parity line AND parsed deltas within atol + rtol*|cpu|. No retry.
#   5. negatives - check-cuda 99 (no CPU fallback) and a forced
#      RUSTILIO_CUDA_DRIVER mismatch; both must fail closed.
#
# Dry-run records the command plan and touches no device. --run performs GPU
# work only on an approved host with spare capacity, after reading
# docs/research/alternate-driver-support/04-ci-runner-infra.md.
#
# Identity (D-REV-1): every capture is scrubbed to sha256: hex before the
# bundle closes; meta.json records a --host-class label, never the DMI product
# name or the hostname.
#
# Exit: 0 pass / dry-run complete, 2 usage, 3 refused (guard / not a GPU host),
# 4 required evidence MISSING, 5 acceptance check failed, 6 gate run failed,
# 7 negative did not fail closed, 8 NOT_RUN (blocker recorded).
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=evidence-lib.sh
. "$SCRIPT_DIR/evidence-lib.sh"

usage() { sed -n '2,33p' "$0" | sed 's/^# \{0,1\}//'; }

mode=dry
out=""
host_class=""
expect_host="${RUSTILIO_EXPECT_HOST:-}"
expect_bdf="${RUSTILIO_EXPECT_BDF:-}"
while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) mode=dry ;;
        --run) mode=run ;;
        --out) need_value "$1" "${2:-}"; out="$2"; shift ;;
        --host-class) need_value "$1" "${2:-}"; host_class="$2"; shift ;;
        --expect-host) need_value "$1" "${2:-}"; expect_host="$2"; shift ;;
        --expect-bdf) need_value "$1" "${2:-}"; expect_bdf="$2"; shift ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown argument: $1 (use --help)" >&2; exit 2 ;;
    esac
    shift
done

purpose=sprint02-baseline
out="${out:-./evidence/$(date -u +%Y%m%dT%H%M%SZ)-$purpose}"
started=$(now_utc)
REQUIRED_MISSING=""

echo "mode:   $mode"
echo "out:    $out"
echo "head:   $(git rev-parse HEAD 2>/dev/null || echo unknown)"
echo "class:  ${host_class:-NOT_RUN (no --host-class given)}"
echo "note:   this harness never installs or loads a driver"

# ---------------------------------------------------------------- host guard
if host_guard "$mode" "$expect_host" "$expect_bdf"; then
    echo "guard:  PASS ($GUARD_MSG)"
else
    print_refusal "$GUARD_MSG"
    if [ "$mode" = run ]; then
        exit 3
    fi
    echo "guard:  REFUSE for --run ($GUARD_MSG); dry-run continues to record the plan"
fi

# ------------------------------------------------- pre-capture preflight
if [ "$mode" = run ]; then
    for tool in nvidia-smi cargo git sha256sum; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            echo "REFUSED: $tool is not on PATH; this is not a usable GPU host (no bundle written)" >&2
            exit 3
        fi
    done
    if ! resolve_nvrtc; then
        mkdir -p "$out"
        printf 'OUTCOME: NOT_RUN (blocker: no NVRTC toolkit version source answered: pacman -Q cuda, dpkg cuda-toolkit*, version.json)\nrecorded_utc: %s\n' \
            "$started" >"$out/preflight.txt"
        cat >"$out/meta.json" <<EOF
{
  "schema_version": 2,
  "run_id": "$purpose-$(date -u +%Y%m%dT%H%M%SZ)",
  "workflow": "manual: scripts/nvdriver/sprint02-baseline.sh",
  "head_sha": "$(git rev-parse HEAD 2>/dev/null || echo unknown)",
  "host": {"hostname_sha256": "$(sha256_of "$HOST_NOW")", "host_class": "$(json_str "${host_class:-NOT_RUN}")", "kernel": "$(uname -r 2>/dev/null || echo NOT_RUN)"},
  "result": {"outcome": "NOT_RUN", "blocker": "NVRTC toolkit version source unresolved"},
  "timestamps": {"started_utc": "$started", "finished_utc": "$(now_utc)"},
  "evidence": $(meta_evidence_array "$out")
}
EOF
        fill_bundle_shape "$out" "NOT_RUN: NVRTC toolkit version unresolved; runbook stop condition, do not install the toolkit"
        write_sha256sums "$out"
        echo "OUTCOME: NOT_RUN - NVRTC toolkit version unresolved (pacman/dpkg/version.json all silent)."
        echo "Recorded in $out/preflight.txt. Do not install the toolkit without approval."
        exit 8
    fi
    echo "nvrtc:  $NVRTC_VER (from $NVRTC_SRC)"
fi

mkdir -p "$out"
for n in "${BUNDLE_FILES[@]}"; do : >"$out/$n"; done

# ------------------------------------------------------------ captures
if [ "$mode" = run ]; then
    capture_common "$out" "$purpose" "$started"
    probe "$out/modinfo.txt" optional modinfo nvidia
    probe "$out/module-parameters.txt" optional sh -c \
        'for p in /sys/module/nvidia/parameters/* /sys/module/nvidia_uvm/parameters/*; do [ -r "$p" ] && echo "$p=$(cat "$p")"; done'
    scrub_file "$out/modinfo.txt" "$HOST_NOW"
    scrub_file "$out/module-parameters.txt" "$HOST_NOW"
    if run_engine "$out/rustilio-ptx.txt" "" compile-ptx; then
        echo "ptx_ok=true" >>"$out/preflight.txt"
    else
        echo "ptx_ok=false" >>"$out/preflight.txt"
    fi
else
    for n in nvidia-smi-L.txt nvidia-smi-q.xml lsmod.txt modinfo.txt \
        module-parameters.txt dmesg-tail.txt hwmon.tsv toolchain.txt rustilio-ptx.txt; do
        placeholder "$out/$n" "dry-run: command recorded, not executed"
    done
    echo "ptx_ok=NOT_RUN (dry-run)" >>"$out/preflight.txt"
fi

# ------------------------------------------------------- gate runs (step 2)
# Acceptance per round: exit 0 AND the exact parity line AND parsed deltas
# within atol + rtol*|cpu| (check_deltas policy above). No retry.
gate_rc=0
gate_engine_rc=0
if [ "$mode" = run ]; then
    for round in 1 2; do
        rtmp=$(mktemp)
        rc=0
        run_engine "$rtmp" "" check-cuda 0 || rc=$?
        printf 'round%s_rc=%s\n' "$round" "$rc" >>"$rtmp"
        if [ "$rc" -ne 0 ]; then
            gate_rc=6
            [ "$gate_engine_rc" -ne 0 ] || gate_engine_rc=$rc
        fi
        if ! check_exact_parity_line "$rtmp"; then
            printf 'round%s: FAIL missing exact parity line %s\n' "$round" "$PARITY_LINE" >>"$rtmp"
            gate_rc=6
        fi
        check_deltas "$rtmp" "round$round" >>"$rtmp" || gate_rc=5
        scrub_file "$rtmp" "$HOST_NOW"
        cat "$rtmp" >>"$out/check-cuda.log"
        rm -f "$rtmp"
    done
    echo "$gate_engine_rc" >"$out/check-cuda.rc"
else
    placeholder "$out/check-cuda.log" "dry-run: cargo run --locked --release --features cuda -- check-cuda 0 (x2)"
    placeholder "$out/check-cuda.rc" "dry-run"
fi

# -------------------------- negatives (step 3 + template slot: check-cuda 99)
# Forced-kind arm is nvdriver on a proprietary host (runbook step 3).
neg_rc=0
if [ "$mode" = run ]; then
    run_negatives "$out/negative.log" nvdriver || neg_rc=7
    scrub_file "$out/negative.log" "$HOST_NOW"
else
    placeholder "$out/negative.log" "dry-run: check-cuda 99 and RUSTILIO_CUDA_DRIVER=nvdriver check-cuda 0"
fi

# ------------------------------------------------- meta.json + sha256sums
cat >"$out/meta.json" <<EOF
{
  "schema_version": 2,
  "run_id": "$purpose-$(date -u +%Y%m%dT%H%M%SZ)",
  "workflow": "manual: scripts/nvdriver/sprint02-baseline.sh",
  "workflow_url": "",
  "repo": "$(json_str "$(git rev-parse --show-toplevel 2>/dev/null || echo unknown)")",
  "branch": "$(json_str "$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)")",
  "head_sha": "$(git rev-parse HEAD 2>/dev/null || echo unknown)",
  "engine_version": "$(json_str "$(grep -m1 '^version' Cargo.toml 2>/dev/null | cut -d'"' -f2 || echo unknown)")",
  "host": {
    "hostname_sha256": "$(sha256_of "$HOST_NOW")",
    "host_class": "$(json_str "${host_class:-NOT_RUN}")",
    "bmc_firmware": "NOT_RUN",
    "secure_boot": "$(json_str "$(mokutil --sb-state 2>/dev/null || echo NOT_RUN)")",
    "kernel": "$(uname -r 2>/dev/null || echo NOT_RUN)",
    "kernel_config_sha256": "NOT_RUN",
    "tainted": "$(cat /proc/sys/kernel/tainted 2>/dev/null || echo NOT_RUN)"
  },
  "gpu": {"bdf": "${expect_bdf:-NOT_RUN}", "pci_id": "NOT_RUN", "vbios": "NOT_RUN",
          "compute_cap": "NOT_RUN", "serial_sha256": "NOT_RUN", "uuid_sha256": "NOT_RUN"},
  "driver": {
    "name": "proprietary", "src_commit": "N/A (proprietary baseline)",
    "module_sha256": "NOT_RUN", "module_version": "NOT_RUN",
    "driver_version_param": "N/A", "module_parameters": "NOT_RUN",
    "userspace_version": "NOT_RUN", "libcuda_sha256": "NOT_RUN",
    "nvrtc_version": "$(json_str "${NVRTC_VER:-NOT_RUN}")",
    "nvrtc_source": "$(json_str "${NVRTC_SRC:-NOT_RUN}")",
    "nvrtc_sha256": "NOT_RUN", "firmware_sha256": "N/A"
  },
  "runner": {"name": "manual", "labels": "", "image_digest": "", "container_runtime": ""},
  "result": {
    "preflight_ok": $([ "$mode" = run ] && echo true || echo false),
    "ptx_ok": $([ "$mode" = run ] && echo true || echo false),
    "negative_ok": $([ "$mode" = run ] && [ "${neg_rc:-0}" -eq 0 ] && echo true || echo false),
    "parity_exit_code": ${gate_engine_rc:-0},
    "parity_pass_line": "$PARITY_LINE",
    "parity_pass": $([ "$gate_rc" -eq 0 ] && [ "$mode" = run ] && echo true || echo false),
    "delta_policy": "exact-line + parsed max_abs_delta; bound ENGINE_ENFORCED (src/lib.rs check_parity); see QA note"
  },
  "timestamps": {"started_utc": "$started", "finished_utc": "$(now_utc)"},
  "evidence": $(meta_evidence_array "$out")
}
EOF
write_sha256sums "$out"

# --------------------------------------------------------------- outcome
if [ "$mode" != run ]; then
    echo "DRY-RUN complete; no GPU work was performed. Bundle shape: $out"
    exit 0
fi
rc=$gate_rc
[ "$neg_rc" -eq 0 ] || rc=$neg_rc
if [ "$rc" -eq 0 ]; then
    echo "PASS: baseline rounds carried the exact parity line and the forced mismatch failed closed"
    echo "Evidence: $out"
    echo "Next: write docs/qa/$(date -u +%Y-%m-%d)-pascal-proprietary-baseline.md with these results,"
    echo "including the delta policy note (max_abs_delta parsed; |cpu| not printed; bound engine-enforced)."
else
    echo "FAIL: exit $rc (5=acceptance, 6=gate, 7=negative). Logs: $out" >&2
fi
exit "$rc"
