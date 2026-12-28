#!/usr/bin/env bash
# sprint03-evidence.sh - nvdriver VFIO evidence bundle (sprint 03).
#
# Evidence only: this harness never installs, loads or unloads a module and
# never mutates the host. It records isolation evidence, revision/firmware
# pins and both gate arms on the approved VFIO guest.
#
#   scripts/nvdriver/sprint03-evidence.sh [--dry-run | --run] [--out DIR]
#       [--nvdriver DIR] [--module FILE] [--firmware FILE]
#       [--firmware-sha256 HEX] [--bdf BDF] [--expect-host HOST]
#       [--host-class LABEL] [--allow-nvdriver-drift] [--post-reboot]
#
#   1. host guard - --run refuses unless RUSTILIO_ALLOW_GPU=1 and the hostname
#      matches --expect-host / RUSTILIO_EXPECT_HOST; a
#      RUSTILIO_GPU_HOST_DENYLIST match always refuses.
#   2. firmware - the expected gp10x.fw SHA-256 is caller-supplied
#      (--firmware-sha256 / RUSTILIO_FW_SHA256), so it cannot be hardcoded
#      upstream; --run REFUSES without it. A computed mismatch FAILS.
#   3. isolation - mandatory BDF evidence (sysfs entry + lspci -Dnns row),
#      IOMMU group, no stock nvidia* module, nvidia_rs loaded. Missing
#      mandatory evidence stops the gate runs (outcome 4).
#   4. revision pin - nvdriver HEAD must match the pinned revision
#      (1980a84); drift FAILS unless --allow-nvdriver-drift records UNPINNED.
#   5. gate runs - asserted (RUSTILIO_CUDA_DRIVER=nvdriver) and auto arms;
#      each needs exit 0 AND the exact parity line AND parsed deltas.
#   6. negatives - check-cuda 99 and a forced RUSTILIO_CUDA_DRIVER=proprietary
#      mismatch (the symmetric arm to sprint02); both must fail closed.
#   7. checklist (observe only) - unload state, fresh-boot stock banner after
#      a reboot (--post-reboot), and no Oops/Xid/DMAR stop signature in dmesg.
#
# Dry-run records the command plan and touches no device. Identity (D-REV-1):
# every capture is scrubbed to sha256: hex before the bundle closes;
# meta.json records a --host-class label, never the DMI product name.
#
# Exit: 0 pass / dry-run complete, 2 usage, 3 refused, 4 required evidence
# MISSING, 5 pin/hash/checklist failed, 6 gate run failed, 7 negative failed.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=evidence-lib.sh
. "$SCRIPT_DIR/evidence-lib.sh"

usage() { sed -n '2,37p' "$0" | sed 's/^# \{0,1\}//'; }

mode=dry out="" module="" firmware="" allow_drift=0 post_reboot=0 host_class=""
nvdriver="${RUSTILIO_NVDRIVER:-/tmp/nvdriver-src}"
fw_sha="${RUSTILIO_FW_SHA256:-}"
bdf="${RUSTILIO_EXPECT_BDF:-}"
expect_host="${RUSTILIO_EXPECT_HOST:-}"
while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) mode=dry ;;
        --run) mode=run ;;
        --out) need_value "$1" "${2:-}"; out="$2"; shift ;;
        --nvdriver) need_value "$1" "${2:-}"; nvdriver="$2"; shift ;;
        --module) need_value "$1" "${2:-}"; module="$2"; shift ;;
        --firmware) need_value "$1" "${2:-}"; firmware="$2"; shift ;;
        --firmware-sha256) need_value "$1" "${2:-}"; fw_sha="$2"; shift ;;
        --bdf) need_value "$1" "${2:-}"; bdf="$2"; shift ;;
        --expect-host) need_value "$1" "${2:-}"; expect_host="$2"; shift ;;
        --host-class) need_value "$1" "${2:-}"; host_class="$2"; shift ;;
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
echo "class:    ${host_class:-NOT_RUN (no --host-class given)}"
echo "note:     evidence-only; never loads or unloads a module"

if host_guard "$mode" "$expect_host" "$bdf"; then
    echo "guard:    PASS ($GUARD_MSG)"
else
    print_refusal "$GUARD_MSG"
    [ "$mode" = run ] && exit 3
    echo "guard:    REFUSE for --run ($GUARD_MSG); dry-run continues to record the plan"
fi
if [ "$mode" = run ] && [ -z "$fw_sha" ]; then
    print_refusal "expected gp10x.fw SHA-256 is required: pass --firmware-sha256 <hex> or set RUSTILIO_FW_SHA256 (the value is not yet known upstream, so it cannot be hardcoded)"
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
if [ "$mode" = run ]; then
    probe "$out/modinfo.txt" required modinfo "$module"
    probe "$out/lsmod.txt" required lsmod
    scrub_file "$out/modinfo.txt" "$HOST_NOW"
    scrub_file "$out/lsmod.txt" "$HOST_NOW"
else
    # dry-run records the plan and probes nothing about the host (the
    # historical bodies ran captures here; that is why they were retired)
    placeholder "$out/modinfo.txt" "dry-run: modinfo recorded, not executed"
    placeholder "$out/lsmod.txt" "dry-run: lsmod recorded, not executed"
fi
echo "=== isolation evidence (mandatory: BDF, IOMMU group, no stock module) ===" >>"$out/preflight.txt"
if [ "$mode" != run ]; then
    verdict_row "$out/preflight.txt" bdf_present N-A "dry-run"
    verdict_row "$out/preflight.txt" iommu_group N-A "dry-run"
    verdict_row "$out/preflight.txt" no_stock_module N-A "dry-run"
    verdict_row "$out/preflight.txt" nvidia_rs_loaded N-A "dry-run"
else
    if [ -n "$bdf" ] && [ -e "/sys/bus/pci/devices/$bdf" ] && lspci -Dnns 2>/dev/null | grep -qi "$bdf"; then
        verdict_row "$out/preflight.txt" bdf_present OK "$bdf (sysfs entry + lspci -Dnns row)"
    else
        verdict_row "$out/preflight.txt" bdf_present MISSING "${bdf:-no --bdf given} (need sysfs entry and lspci -Dnns row)"
        REQUIRED_MISSING="$REQUIRED_MISSING bdf_present"
    fi
    iommu=""
    [ -n "$bdf" ] && iommu=$(readlink -f "/sys/bus/pci/devices/$bdf/iommu_group" 2>/dev/null) || iommu=""
    if [ -n "$iommu" ]; then
        verdict_row "$out/preflight.txt" iommu_group OK "$(basename "$iommu")"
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

# nvdriver revision pin (prefix match); drift FAILS unless allowed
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
    # no capture_common in dry-run: it queries the GPU (nvidia-smi); the plan
    # is recorded as placeholders instead
    for n in nvidia-smi-L.txt nvidia-smi-q.xml dmesg-tail.txt hwmon.tsv         module-parameters.txt toolchain.txt rustilio-ptx.txt check-cuda.log         check-cuda.rc negative.log; do
        placeholder "$out/$n" "dry-run: command recorded, not executed"
    done
    echo "ptx_ok=NOT_RUN (dry-run)" >>"$out/preflight.txt"
    verdict_row "$out/preflight.txt" unload N-A "dry-run"
    verdict_row "$out/preflight.txt" reboot_fresh_stock_returns N-A "dry-run; rerun with --run [--post-reboot]"
    verdict_row "$out/preflight.txt" no_oops_xid_dmar N-A "dry-run"
else
    capture_common "$out" "$purpose" "$started"
    probe "$out/module-parameters.txt" optional sh -c \
        'for p in /sys/module/nvidia_rs/parameters/* /sys/module/nvidia/parameters/*; do [ -r "$p" ] && echo "$p=$(cat "$p")"; done'
    scrub_file "$out/module-parameters.txt" "$HOST_NOW"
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
        scrub_file "$out/dmesg-tail.txt" "$HOST_NOW"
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
            scrub_file "$rtmp" "$HOST_NOW"
            cat "$rtmp" >>"$out/check-cuda.log"
            rm -f "$rtmp"
        done
        echo "$gate_rc" >"$out/check-cuda.rc"
    fi

    # ---- negatives (template slots: check-cuda 99 + forced-driver-mismatch).
    # On this nvdriver host the forced kind is proprietary (sprint02 asserts
    # nvdriver on a proprietary host; this is the symmetric arm).
    run_negatives "$out/negative.log" proprietary || neg_rc=7
    scrub_file "$out/negative.log" "$HOST_NOW"
fi

# ------------------------------------------------- meta.json + sha256sums
cat >"$out/meta.json" <<EOF
{
  "schema_version": 2,
  "run_id": "$purpose-$(date -u +%Y%m%dT%H%M%SZ)",
  "workflow": "manual: scripts/nvdriver/sprint03-evidence.sh",
  "workflow_url": "",
  "repo": "$(json_str "$(git rev-parse --show-toplevel 2>/dev/null || echo unknown)")",
  "branch": "$(json_str "$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)")",
  "head_sha": "$(git rev-parse HEAD 2>/dev/null || echo unknown)",
  "engine_version": "$(json_str "$(grep -m1 '^version' Cargo.toml 2>/dev/null | cut -d'"' -f2 || echo unknown)")",
  "host": {"hostname_sha256": "$(sha256_of "$HOST_NOW")", "host_class": "$(json_str "${host_class:-NOT_RUN}")",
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
    echo "Next: write docs/qa/$(date -u +%Y-%m-%d)-nvdriver-vfio-evidence.md citing this bundle and the stock baseline note."
else
    echo "FAIL: exit $rc (4=required evidence missing:$REQUIRED_MISSING, 5=pin/hash/checklist, 6=gate, 7=negative). Logs: $out" >&2
fi
exit "$rc"
