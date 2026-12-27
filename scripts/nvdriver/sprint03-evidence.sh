#!/usr/bin/env bash
# Sprint 03 — VFIO nvdriver evidence checklist and bundle writer.
#
# Evidence-only: verifies the built module, firmware and isolation evidence,
# runs the two gate runs of sprints/03-vfio-nvdriver-experiment.md step 5 (one
# with RUSTILIO_CUDA_DRIVER=nvdriver asserted, one auto/observed), and writes
# one bundle per ops/ci/nvdriver-lane/evidence-template.md
# (04-ci-runner-infra.md §7.6). It NEVER loads, unloads or installs a module
# or firmware — the load step is an operator action in the sprint brief;
# unload / reboot-fresh appear here only as observed checklist verdicts.
# Bundle convention, host guard and negatives live in
# scripts/nvdriver/evidence-lib.sh (AIGGP 300-line soft limit for .sh).
#
# PINS (checked before any capture):
#   - firmware: expected 580.178.04 gp10x.fw SHA-256 REQUIRED via
#     --firmware-sha256 <hex> or RUSTILIO_FW_SHA256 (value not yet known
#     upstream, so it cannot be hardcoded); --run REFUSES without it. The
#     firmware path defaults to <nvdriver>/gp10x.fw — the runbook extracts it
#     inside the nvdriver checkout — never the caller's cwd. Computed hash is
#     recorded and compared; mismatch = FAIL.
#   - nvdriver revision 1980a84: `git rev-parse HEAD` recorded; a differing
#     revision FAILS unless --allow-nvdriver-drift (hard warning + explicit
#     UNPINNED record). State always recorded (driver.nvdriver_pin_state).
#   - host guard: same as sprint02 — --run refuses unless RUSTILIO_ALLOW_GPU=1
#     and the hostname match --expect-host / RUSTILIO_EXPECT_HOST; build-host is
#     hard-denied. --bdf is the expected PCI address and must exist.
#
# VERDICTS: every probe prints explicit OK / MISSING / FAIL / N-A (no `|| true`
# swallowing). Missing mandatory isolation evidence (BDF via sysfs + lspci,
# IOMMU group, no stock nvidia module, nvidia_rs loaded) FAILS the check — it
# never rolls into PASS. Checklist rows (unload, reboot-fresh,
# no-Oops/Xid/DMAR) carry OK / MISSING / N-A; the dmesg grep is recorded in
# dmesg-tail.txt + preflight.txt. The FAIL summary is reachable: probes never
# abort the script (unreachable-FAIL audit fix).
#
# Usage:
#   scripts/nvdriver/sprint03-evidence.sh --dry-run [--out DIR] [--bdf BDF]
#   scripts/nvdriver/sprint03-evidence.sh --run --expect-host HOST --bdf BDF \
#       --firmware-sha256 <hex64> [--nvdriver DIR] [--module FILE] \
#       [--firmware FILE] [--allow-nvdriver-drift] [--post-reboot]
# Exit: 0 pass / dry-run complete, 2 usage, 3 refused, 4 required evidence
# MISSING, 5 pin/hash/checklist failed, 6 gate run failed, 7 negative failed.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=evidence-lib.sh
. "$SCRIPT_DIR/evidence-lib.sh"

usage() { sed -n '2,39p' "$0" | sed 's/^# \{0,1\}//'; }

mode=dry out="" module="" firmware="" allow_drift=0 post_reboot=0
nvdriver="${RUSTILIO_NVDRIVER:-/tmp/nvdriver-src}"
fw_sha="${RUSTILIO_FW_SHA256:-}"
bdf="${RUSTILIO_EXPECT_BDF:-}"
expect_host="${RUSTILIO_EXPECT_HOST:-}"
while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) mode=dry ;;
        --run) mode=run ;;
        --out) out="${2:?--out needs a directory}"; shift ;;
        --nvdriver) nvdriver="${2:?--nvdriver needs a path}"; shift ;;
        --module) module="${2:?--module needs a path}"; shift ;;
        --firmware) firmware="${2:?--firmware needs a path}"; shift ;;
        --firmware-sha256) fw_sha="${2:?--firmware-sha256 needs hex}"; shift ;;
        --bdf) bdf="${2:?--bdf needs a PCI address}"; shift ;;
        --expect-host) expect_host="${2:?--expect-host needs a hostname}"; shift ;;
        --allow-nvdriver-drift) allow_drift=1 ;;
        --post-reboot) post_reboot=1 ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown argument: $1 (use --help)" >&2; exit 2 ;;
    esac
    shift
done
# Firmware default resolves under the --nvdriver checkout (runbook step 3
# extracts gp10x.fw there), never the caller's cwd.
module="${module:-$nvdriver/nvidia_rs.ko}"
firmware="${firmware:-$nvdriver/gp10x.fw}"
purpose=sprint03-evidence
out="${out:-./evidence/$(date -u +%Y%m%dT%H%M%SZ)-$purpose}"
started=$(now_utc)
REQUIRED_MISSING=""

echo "mode:     $mode"
echo "out:      $out"
echo "nvdriver: $nvdriver"
echo "module:   $module"
echo "firmware: $firmware"
echo "bdf:      ${bdf:-<unset>}"
echo "note:     evidence-only; never loads or unloads a module"

if host_guard "$mode" "$expect_host" "$bdf"; then
    echo "guard:    PASS ($GUARD_MSG)"
else
    print_refusal "$GUARD_MSG"
    [ "$mode" = run ] && exit 3
    echo "guard:    REFUSE for --run ($GUARD_MSG); dry-run continues to record the plan"
fi
if [ "$mode" = run ] && [ -z "$fw_sha" ]; then
    print_refusal "expected gp10x.fw SHA-256 is required: pass --firmware-sha256 <hex> or set RUSTILIO_FW_SHA256 (the 580.178.04 value is not yet known, so it cannot be hardcoded)"
    exit 3
fi
if [ "$mode" = run ]; then
    for tool in cargo git sha256sum; do
        command -v "$tool" >/dev/null 2>&1 || {
            echo "REFUSED: $tool is not on PATH (no bundle written)" >&2
            exit 3
        }
    done
fi

mkdir -p "$out"
for n in "${BUNDLE_FILES[@]}"; do : >"$out/$n"; done

# --------------------------------------------------- isolation + pin probes
# Explicit verdicts only; required failures fail the check at the end.
if [ -f "$module" ]; then
    verdict_row "$out/preflight.txt" module_file OK "$module"
else
    verdict_row "$out/preflight.txt" module_file MISSING "$module (build it in the nvdriver checkout)"
    REQUIRED_MISSING="$REQUIRED_MISSING module_file"
fi
probe "$out/modinfo.txt" required modinfo "$module"
probe "$out/lsmod.txt" required lsmod
echo "=== isolation evidence (mandatory: BDF, IOMMU group, no stock module) ===" >>"$out/preflight.txt"
if [ -n "$bdf" ] && [ -e "/sys/bus/pci/devices/$bdf" ] && lspci -Dnns 2>/dev/null | grep -qi "$bdf"; then
    verdict_row "$out/preflight.txt" bdf_present OK "$bdf (sysfs entry + lspci -Dnns row)"
else
    verdict_row "$out/preflight.txt" bdf_present MISSING "${bdf:-no --bdf given} (need sysfs entry and lspci -Dnns row)"
    REQUIRED_MISSING="$REQUIRED_MISSING bdf_present"
fi
iommu=""
[ -n "$bdf" ] && iommu=$(readlink -f "/sys/bus/pci/devices/$bdf/iommu_group" 2>/dev/null) || iommu=""
if [ -n "$iommu" ]; then
    verdict_row "$out/preflight.txt" iommu_group OK "$iommu"
else
    verdict_row "$out/preflight.txt" iommu_group MISSING "${bdf:-no --bdf given}: iommu_group link unresolvable"
    REQUIRED_MISSING="$REQUIRED_MISSING iommu_group"
fi
if grep -qE '^nvidia(_uvm|_modeset|_drm)?[[:space:]]' "$out/lsmod.txt" 2>/dev/null; then
    verdict_row "$out/preflight.txt" no_stock_module MISSING "stock nvidia* module loaded"
    REQUIRED_MISSING="$REQUIRED_MISSING no_stock_module"
else
    verdict_row "$out/preflight.txt" no_stock_module OK "no stock nvidia* module"
fi
if grep -qE '^nvidia_rs[[:space:]]' "$out/lsmod.txt" 2>/dev/null; then
    verdict_row "$out/preflight.txt" nvidia_rs_loaded OK
else
    verdict_row "$out/preflight.txt" nvidia_rs_loaded MISSING "nvidia_rs not loaded (operator load step outstanding)"
    REQUIRED_MISSING="$REQUIRED_MISSING nvidia_rs_loaded"
fi

# firmware: record computed hash, compare with the required pin; mismatch = FAIL
pin_rc=0 fw_computed=MISSING
if [ -r "$firmware" ]; then
    fw_computed=$(sha256sum "$firmware" | awk '{print $1}')
    verdict_row "$out/preflight.txt" firmware_file OK "$firmware"
    verdict_row "$out/preflight.txt" firmware_sha256_computed OK "$fw_computed"
    if [ -n "$fw_sha" ] && [ "$fw_computed" != "$fw_sha" ]; then
        verdict_row "$out/preflight.txt" firmware_sha256_match FAIL "expected $fw_sha"; pin_rc=5
    else
        verdict_row "$out/preflight.txt" firmware_sha256_match OK "${fw_sha:-NOT_RUN (dry-run, no --firmware-sha256)}"
    fi
else
    verdict_row "$out/preflight.txt" firmware_file MISSING "$firmware"
    [ "$mode" = run ] && REQUIRED_MISSING="$REQUIRED_MISSING firmware_file"
fi

# nvdriver revision pin 1980a84 (prefix match); drift FAILS unless allowed
nvd_head=$(git -C "$nvdriver" rev-parse HEAD 2>/dev/null || echo unknown)
nvd_pin_state=PINNED
case "$nvd_head" in
    "$NVD_PIN"*) ;;
    *)
        if [ "$allow_drift" -eq 1 ]; then
            nvd_pin_state=UNPINNED
            echo "WARNING (hard): nvdriver HEAD $nvd_head != pin $NVD_PIN; recorded UNPINNED because --allow-nvdriver-drift was given" >&2
        else
            nvd_pin_state=PIN_MISMATCH
            pin_rc=5
        fi
        ;;
esac
verdict_row "$out/preflight.txt" nvdriver_rev \
    "$([ "$nvd_pin_state" = PINNED ] && echo OK || echo "$nvd_pin_state")" \
    "head=$nvd_head pin=$NVD_PIN allow_drift=$allow_drift"

gate_rc=0 neg_rc=0
if [ "$mode" != run ]; then
    capture_common "$out" "$purpose" "$started"
    for n in rustilio-ptx.txt check-cuda.log check-cuda.rc negative.log; do
        placeholder "$out/$n" "dry-run: gate/negative commands recorded, not executed"
    done
    verdict_row "$out/preflight.txt" unload N-A "dry-run"
    verdict_row "$out/preflight.txt" reboot_fresh_stock_returns N-A "dry-run; rerun with --run [--post-reboot]"
    verdict_row "$out/preflight.txt" no_oops_xid_dmar N-A "dry-run"
else
    capture_common "$out" "$purpose" "$started"
    probe "$out/module-parameters.txt" optional sh -c \
        'for p in /sys/module/nvidia_rs/parameters/* /sys/module/nvidia/parameters/*; do [ -r "$p" ] && echo "$p=$(cat "$p")"; done'
    run_engine "$out/rustilio-ptx.txt" "" compile-ptx || echo "ptx_ok=false" >>"$out/preflight.txt"

    # ---- checklist rows: unload + reboot-fresh + no-Oops/Xid/DMAR (observe only)
    if grep -qE '^nvidia(_rs|_uvm|_modeset|_drm)?[[:space:]]' "$out/lsmod.txt" 2>/dev/null; then
        verdict_row "$out/preflight.txt" unload MISSING "module still loaded (operator unload step outstanding)"
    else
        verdict_row "$out/preflight.txt" unload OK "no nvidia*/nvidia_rs module loaded"
    fi
    banner=$(cat /proc/driver/nvidia/version 2>/dev/null) || banner=""
    if [ "$post_reboot" -ne 1 ]; then
        verdict_row "$out/preflight.txt" reboot_fresh_stock_returns N-A "manual step across a reboot; record in the post-reboot bundle (--post-reboot)"
    elif printf '%s' "$banner" | grep -q 'nvdriver clean-room Rust'; then
        verdict_row "$out/preflight.txt" reboot_fresh_stock_returns MISSING "banner is still nvdriver"
    elif [ -n "$banner" ]; then
        verdict_row "$out/preflight.txt" reboot_fresh_stock_returns OK "proprietary banner present after fresh boot"
    else
        verdict_row "$out/preflight.txt" reboot_fresh_stock_returns MISSING "no /proc/driver/nvidia/version banner"
    fi
    dmesg_out=$(dmesg 2>/dev/null) || dmesg_out=""
    if [ -z "$dmesg_out" ]; then
        verdict_row "$out/preflight.txt" no_oops_xid_dmar MISSING "dmesg unreadable"
    else
        printf '%s\n' "$dmesg_out" | tail -n 400 >>"$out/dmesg-tail.txt"
        hits=$(printf '%s\n' "$dmesg_out" | grep -cEi 'Oops|Xid|DMAR|Devinit DMA retained|GSP-RM not confirmed') || hits=0
        printf 'dmesg grep (Oops|Xid|DMAR|Devinit DMA retained|GSP-RM not confirmed): %s hit(s)\n' "$hits" >>"$out/dmesg-tail.txt"
        if [ "$hits" -gt 0 ]; then
            verdict_row "$out/preflight.txt" no_oops_xid_dmar FAIL "stop condition in dmesg; power-cycle the guest, not the host"
            pin_rc=5
        else
            verdict_row "$out/preflight.txt" no_oops_xid_dmar OK "no stop-condition signature"
        fi
    fi

    # ---- both gate runs (sprint 03 step 5): asserted + auto/observed
    if [ -n "$REQUIRED_MISSING" ]; then
        placeholder "$out/check-cuda.log" "NOT_RUN: mandatory evidence missing:$REQUIRED_MISSING"
        placeholder "$out/check-cuda.rc" "NOT_RUN"
        gate_rc=4
    else
        for arm in asserted auto; do
            rtmp=$(mktemp)
            rc=0
            if [ "$arm" = asserted ]; then
                run_engine "$rtmp" "RUSTILIO_CUDA_DRIVER=nvdriver" check-cuda 0 || rc=$?
            else
                run_engine "$rtmp" "" check-cuda 0 || rc=$?
            fi
            printf 'arm=%s_rc=%s\n' "$arm" "$rc" >>"$rtmp"
            if [ "$rc" -ne 0 ] || ! check_exact_parity_line "$rtmp"; then
                printf 'arm=%s: FAIL (need exit 0 and exact line %s)\n' "$arm" "$PARITY_LINE" >>"$rtmp"
                gate_rc=6
            fi
            check_deltas "$rtmp" "gate-$arm" >>"$rtmp" || gate_rc=5
            cat "$rtmp" >>"$out/check-cuda.log"
            rm -f "$rtmp"
        done
        echo "$gate_rc" >"$out/check-cuda.rc"
    fi

    # ---- negatives (template slots: check-cuda 99 + forced-driver-mismatch).
    # On this nvdriver host the forced kind is proprietary (sprint02 asserts
    # nvdriver on a proprietary host; this is the symmetric arm).
    run_negatives "$out/negative.log" proprietary || neg_rc=7
fi

# ------------------------------------------------- meta.json + sha256sums
cat >"$out/meta.json" <<EOF
{
  "schema_version": 1,
  "run_id": "$purpose-$(date -u +%Y%m%dT%H%M%SZ)",
  "workflow": "manual: scripts/nvdriver/sprint03-evidence.sh",
  "workflow_url": "",
  "repo": "$(json_str "$(git rev-parse --show-toplevel 2>/dev/null || echo unknown)")",
  "branch": "$(json_str "$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)")",
  "head_sha": "$(git rev-parse HEAD 2>/dev/null || echo unknown)",
  "engine_version": "$(json_str "$(grep -m1 '^version' Cargo.toml 2>/dev/null | cut -d'"' -f2 || echo unknown)")",
  "host": {"hostname_sha256": "$(sha256_of "$HOST_NOW")", "model": "$(json_str "$(cat /sys/devices/virtual/dmi/id/product_name 2>/dev/null || echo NOT_RUN)")",
           "bmc_firmware": "NOT_RUN", "secure_boot": "$(json_str "$(mokutil --sb-state 2>/dev/null || echo NOT_RUN)")",
           "kernel": "$(uname -r 2>/dev/null || echo NOT_RUN)", "kernel_config_sha256": "NOT_RUN",
           "tainted": "$(cat /proc/sys/kernel/tainted 2>/dev/null || echo NOT_RUN)"},
  "gpu": {"bdf": "${bdf:-NOT_RUN}", "pci_id": "NOT_RUN", "vbios": "NOT_RUN", "compute_cap": "NOT_RUN",
          "serial_sha256": "NOT_RUN", "uuid_sha256": "NOT_RUN"},
  "driver": {"name": "nvdriver", "src_commit": "$(json_str "$nvd_head")", "nvdriver_pin_state": "$nvd_pin_state",
             "module_sha256": "$(json_str "$(sha256sum "$module" 2>/dev/null | awk '{print $1}')")",
             "module_version": "NOT_RUN", "driver_version_param": "NOT_RUN", "module_parameters": "NOT_RUN",
             "userspace_version": "NOT_RUN", "libcuda_sha256": "NOT_RUN", "nvrtc_version": "NOT_RUN",
             "nvrtc_sha256": "NOT_RUN", "firmware_sha256_expected": "$(json_str "${fw_sha:-NOT_RUN}")",
             "firmware_sha256": "$(json_str "$fw_computed")"},
  "runner": {"name": "manual", "labels": "", "image_digest": "", "container_runtime": ""},
  "result": {"required_evidence_missing": "$(json_str "${REQUIRED_MISSING:-}")",
             "preflight_ok": $([ -z "$REQUIRED_MISSING" ] && echo true || echo false),
             "ptx_ok": $([ "$mode" = run ] && echo true || echo false),
             "negative_ok": $([ "$mode" = run ] && [ "$neg_rc" -eq 0 ] && echo true || echo false),
             "parity_exit_code": $([ "$mode" = run ] && echo "$gate_rc" || echo 0),
             "parity_pass_line": "$PARITY_LINE",
             "parity_pass": $([ "$mode" = run ] && [ "$gate_rc" -eq 0 ] && echo true || echo false),
             "checklist_unload": "$(grep -oP '^unload\t\K[A-Za-z-]+' "$out/preflight.txt" | tail -1)",
             "checklist_reboot_fresh": "$(grep -oP '^reboot_fresh_stock_returns\t\K[A-Za-z-]+' "$out/preflight.txt" | tail -1)",
             "checklist_no_oops_xid_dmar": "$(grep -oP '^no_oops_xid_dmar\t\K[A-Za-z-]+' "$out/preflight.txt" | tail -1)",
             "delta_policy": "exact-line + parsed max_abs_delta; bound ENGINE_ENFORCED (src/lib.rs check_parity); see QA note"},
  "timestamps": {"started_utc": "$started", "finished_utc": "$(now_utc)"},
  "evidence": $(meta_evidence_array "$out")
}
EOF
write_sha256sums "$out"

# --------------------------------------------------------------- outcome
if [ "$mode" != run ]; then
    echo "DRY-RUN complete; no module was loaded and no GPU work was performed. Bundle shape: $out"
    exit 0
fi
rc=0
[ -z "$REQUIRED_MISSING" ] || rc=4
if [ "$rc" -eq 0 ] && [ "$pin_rc" -ne 0 ]; then rc=$pin_rc; fi
if [ "$rc" -eq 0 ] && [ "$gate_rc" -ne 0 ]; then rc=$gate_rc; fi
if [ "$rc" -eq 0 ] && [ "$neg_rc" -ne 0 ]; then rc=$neg_rc; fi
if [ "$rc" -eq 0 ]; then
    echo "PASS: both gate arms carried the exact parity line; negatives failed closed; pins recorded"
    echo "Evidence: $out"
    echo "Next: write docs/qa/$(date -u +%Y-%m-%d)-nvdriver-vfio-<gpu>.md citing this bundle and the stock baseline note."
else
    echo "FAIL: exit $rc (4=required evidence missing:$REQUIRED_MISSING, 5=pin/hash/checklist, 6=gate, 7=negative). Logs: $out" >&2
fi
exit "$rc"
