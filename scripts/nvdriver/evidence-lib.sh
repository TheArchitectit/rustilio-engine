#!/usr/bin/env bash
# Shared evidence-bundle helpers for the nvdriver sprint harnesses. Sourced by
# scripts/nvdriver/sprint02-baseline.sh and sprint03-evidence.sh; never run it
# directly. SPLIT (AIGGP 300 soft / 500 hard lines per .sh,
# 05-spec-guardrails-aiggp.md Sec. 6 / R-10 "split, not override"): both sprint
# scripts share the bundle shape, host guard and negative tests, so those live
# here and each caller stays under the 300-line soft limit.
#
# BUNDLE CONVENTION: each script writes into `--out <dir>` (default
# ./evidence/<date>-<purpose>/) and always carries the full file list from
# ops/ci/nvdriver-lane/evidence-template.md (= 04-ci-runner-infra.md Sec. 7.6); a
# capture that could not run writes a MISSING/NOT_RUN verdict line instead of
# output (captures are individually non-fatal). sha256sums.txt covers every
# other file. Host identity (hostname, GPU serial, GPU UUID) appears only as
# sha256 hex, never as plain text: every capture passes scrub_file before the
# bundle closes (D-REV-1).
#
# FIXES over the v0.1.0-alpha.18 bodies (historical bodies recoverable from the
# merge parent and the tag only):
#   1. option values can no longer swallow flags. need_value rejects a missing
#      or option-like value, so `--expect-host --run` is a usage error instead
#      of silently eating --run as a hostname;
#   2. every capture is identity-scrubbed. Hostname echoes, bare and GPU-prefixed
#      UUIDs and XML serial/uuid tags become sha256: hex, and meta.json records
#      a host_class label instead of the DMI product name.
# The retirement stubs that replaced the historical bodies are removed: the
# no-stub rule wants real code or honest absence, never inert placeholders.

PARITY_LINE='CUDA parity PASS (atol=1e-5, rtol=1e-5)' # src/main.rs check_cuda, whole line
ATOL='1e-5' # src/lib.rs check_parity tolerances
RTOL='1e-5'
NVD_PIN='1980a84' # nvdriver revision pin (sprint 03; 04-ci-runner-infra.md Sec. 6.4)

# The exact Sec. 7.6 bundle file list; nothing else belongs in the bundle.
BUNDLE_FILES=(
    meta.json preflight.txt toolchain.txt nvidia-smi-L.txt nvidia-smi-q.xml
    hwmon.tsv lsmod.txt modinfo.txt module-parameters.txt dmesg-tail.txt
    rustilio-ptx.txt check-cuda.log check-cuda.rc negative.log sha256sums.txt
)

sha256_of() { printf '%s' "$1" | sha256sum | awk '{print $1}'; }
now_utc() { date -u +%Y-%m-%dT%H:%M:%SZ; }
json_str() {
    local s=${1//\\/\\\\}
    s=${s//\"/\\\"}
    s=${s//$'\n'/\\n}
    printf '%s' "$s"
}

# need_value <flag> <value...> - every value-taking option calls this BEFORE
# shifting: a missing, empty or option-like value is a usage error (exit 2).
# This is the flag-swallow fix: `--expect-host --run` used to consume --run as
# the hostname value, so the run flag vanished. A value may not start with '-'.
need_value() {
    local flag="$1"
    shift
    if [ $# -lt 1 ] || [ -z "${1:-}" ] || [ "${1#-}" != "$1" ]; then
        printf 'usage error: %s needs a value (got %s); values may not start with -\n' \
            "$flag" "${1:-<none>}" >&2
        exit 2
    fi
}

# probe <file> <required|optional> <cmd...> - capture with an explicit
# verdict=OK|MISSING line; NEVER aborts the caller (unreachable-FAIL fix).
# Failures of `required` probes aggregate in $REQUIRED_MISSING.
probe() {
    local f="$1" req="$2" rc=0
    shift 2
    "$@" >"$f" 2>&1 || rc=$?
    if [ "$rc" -eq 0 ] && [ -s "$f" ]; then
        printf '\nverdict=OK cmd=%s\n' "$*" >>"$f"
        return 0
    fi
    if [ "$rc" -eq 0 ]; then
        printf 'verdict=MISSING reason=empty-output cmd=%s\n' "$*" >"$f"
    else
        printf 'verdict=MISSING reason=command-failed rc=%s cmd=%s\n' "$rc" "$*" >"$f"
    fi
    [ "$req" = required ] && REQUIRED_MISSING="${REQUIRED_MISSING} $(basename "$f")"
    return 0
}

placeholder() { printf 'NOT_RUN (%s)\n' "$2" >"$1"; } # dry-run / NOT_RUN stand-in
verdict_row() { printf '%s\t%s\t%s\n' "$2" "$3" "$4" >>"$1"; } # name<TAB>verdict<TAB>note

# scrub_identity <file> - replace raw GPU serial/UUID XML tag values with
# sha256: hex (nvidia-smi -q -x shape).
scrub_identity() {
    local f="$1" tag v h content
    [ -s "$f" ] || return 0
    content=$(cat "$f")
    for tag in serial_number uuid; do
        v=$(printf '%s\n' "$content" | sed -n "s/.*<$tag>\(.*\)<\/$tag>.*/\1/p" | head -1)
        [ -n "$v" ] || continue
        h=$(sha256_of "$v")
        content=${content//"$v"/sha256:$h}
    done
    printf '%s\n' "$content" >"$f"
}

# scrub_uuids <file> - bare and GPU-prefixed UUIDs anywhere in a capture
# (nvidia-smi -L prints them plainly) become sha256: hex.
scrub_uuids() {
    local f="$1" content v h vals
    [ -s "$f" ] || return 0
    content=$(cat "$f")
    vals=$(printf '%s\n' "$content" | grep -oE \
        'GPU-[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}' \
        | sort -u || true)
    for v in $vals; do
        h=$(sha256_of "$v")
        content=${content//"$v"/sha256:$h}
    done
    printf '%s\n' "$content" >"$f"
}

# scrub_hostname <file> [name] - a capture that echoed the hostname (dmesg,
# tool banners) carries sha256: hex instead. Name defaults to $HOST_NOW.
scrub_hostname() {
    local f="$1" name="${2:-${HOST_NOW:-}}" short hcontent
    [ -s "$f" ] || return 0
    [ -n "$name" ] || return 0
    short=${name%%.*}
    hcontent=$(cat "$f")
    hcontent=${hcontent//"$name"/sha256:$(sha256_of "$name")}
    if [ -n "$short" ] && [ "$short" != "$name" ]; then
        hcontent=${hcontent//"$short"/sha256:$(sha256_of "$short")}
    fi
    printf '%s\n' "$hcontent" >"$f"
}

# scrub_file <file> [hostname] - the full identity scrub applied to every
# capture before the bundle closes.
scrub_file() {
    scrub_identity "$1"
    scrub_uuids "$1"
    scrub_hostname "$1" "${2:-}"
}

# run_engine <log> <env-assignments-or-empty> <engine args...> - append one
# engine invocation with its rc; returns the rc; never aborts the caller.
run_engine() {
    local log="$1" envs="$2" rc=0
    shift 2
    printf '\n=== cmd: %s cargo run --locked --release --features cuda -- %s ===\n' \
        "${envs:-<no env>}" "$*" >>"$log"
    if [ -n "$envs" ]; then
        # shellcheck disable=SC2086 # space-separated VAR=val list on purpose
        env $envs cargo run --locked --release --features cuda -- "$@" >>"$log" 2>&1 || rc=$?
    else
        cargo run --locked --release --features cuda -- "$@" >>"$log" 2>&1 || rc=$?
    fi
    printf 'rc=%s\n' "$rc" >>"$log"
    return "$rc"
}

check_exact_parity_line() { grep -qxF "$PARITY_LINE" "$1"; }

# run_negatives <log> <forced_kind> - the template's two negative slots
# (evidence-template.md). (1) check-cuda 99: non-zero exit, no parity line, no
# CPU `generation=` fallback. (2) forced mismatch RUSTILIO_CUDA_DRIVER=<kind>:
# non-zero exit, error text naming the forced kind (src/driver.rs enforce():
# "RUSTILIO_CUDA_DRIVER requires <kind> but the probe found ..."), no parity
# line. Both arms always run and record; 0 if both behaved, else 7.
run_negatives() {
    local log="$1" kind="$2" rc neg=0
    echo "=== negative 1: invalid ordinal (check-cuda 99) - no CPU fallback ===" >>"$log"
    rc=0
    run_engine "$log" "" check-cuda 99 || rc=$?
    if [ "$rc" -eq 0 ] || grep -q 'CUDA parity PASS' "$log" || grep -q 'generation=' "$log"; then
        echo "negative1 FAIL: must exit non-zero with no parity line and no CPU generation" >>"$log"
        neg=7
    else
        echo "negative1 OK: rc=$rc, no parity line, no CPU generation" >>"$log"
    fi
    echo "=== negative 2: forced driver mismatch (RUSTILIO_CUDA_DRIVER=$kind) ===" >>"$log"
    rc=0
    run_engine "$log" "RUSTILIO_CUDA_DRIVER=$kind" check-cuda 0 || rc=$?
    if [ "$rc" -eq 0 ] || ! grep -q "RUSTILIO_CUDA_DRIVER requires $kind" "$log" ||
        grep -q 'CUDA parity PASS' "$log"; then
        echo "negative2 FAIL: must exit non-zero, name the forced kind $kind, and print no parity line" >>"$log"
        neg=7
    else
        echo "negative2 OK: rc=$rc, names forced kind $kind, no parity line" >>"$log"
    fi
    return "$neg"
}

# check_deltas <log> <label> - parse machine-readable `max_abs_delta=<v>`
# lines. No parseable line -> delta_source=none, return 0 (documented
# fallback: exact-line only; the QA note must say so). Unparseable/non-finite
# -> return 1 (FAIL). Bound `v <= atol + rtol*|cpu|` cannot be recomputed from
# the log: the engine prints no paired |cpu| at the argmax, and src/lib.rs
# check_parity already rejects any element outside that bound before the PASS
# line can print. When the log prints `CPU <x>` magnitudes we cross-check
# atol + rtol*max|x|; otherwise delta_bound=ENGINE_ENFORCED. QA note mirrors.
check_deltas() {
    local log="$1" label="$2" v n=0 bad=0 cmax="" bound="" vals
    vals=$(grep -oE 'max_abs_delta=[0-9.eE+-]+' "$log" 2>/dev/null | cut -d= -f2 || true)
    if [ -z "$vals" ]; then
        printf 'delta_source=none label=%s fallback=exact-line-only note=engine-printed-no-machine-readable-delta\n' "$label"
        return 0
    fi
    cmax=$(grep -oE 'CPU -?[0-9.eE+-]+' "$log" 2>/dev/null | awk '{print $2}' | sort -g | tail -1 || true)
    if [ -n "$cmax" ]; then
        bound=$(awk -v a="$ATOL" -v r="$RTOL" -v c="$cmax" \
            'BEGIN{ if (c<0) c=-c; printf "%.9e", a + r*c }')
    fi
    while read -r v; do
        [ -n "$v" ] || continue
        n=$((n + 1))
        if ! printf '%s' "$v" | grep -qE '^[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?$'; then
            printf 'delta BAD value=%s label=%s\n' "$v" "$label"
            bad=1
            continue
        fi
        if [ -n "$bound" ] && ! awk -v v="$v" -v b="$bound" 'BEGIN{exit !(v+0 <= b+0)}'; then
            printf 'delta OUT_OF_BOUND value=%s bound=%s(atol+rtol*|cpu|) label=%s\n' "$v" "$bound" "$label"
            bad=1
        fi
    done <<EOF
$vals
EOF
    [ "$bad" -eq 0 ] || return 1
    printf 'delta_source=max_abs_delta label=%s count=%s bound_check=%s paired_cpu=%s\n' \
        "$label" "$n" \
        "$([ -n "$bound" ] && echo "RECOMPUTED:$bound" || echo ENGINE_ENFORCED)" \
        "$([ -n "$cmax" ] && echo "$cmax" || echo not-printed)"
    return 0
}

# meta_evidence_array <outdir> - {path,sha256} for every file except meta.json
# and sha256sums.txt (a file cannot hash itself).
meta_evidence_array() {
    local out="$1" f b first=1
    printf '['
    for f in "$out"/*; do
        b=$(basename "$f")
        case "$b" in meta.json | sha256sums.txt) continue ;; esac
        [ "$first" -eq 1 ] || printf ','
        first=0
        printf '\n    {"path": "%s", "sha256": "%s"}' "$b" "$(sha256sum "$f" | awk '{print $1}')"
    done
    printf '\n  ]'
}

write_sha256sums() { # authoritative manifest over every other bundle file
    local out="$1" f
    : >"$out/sha256sums.txt"
    for f in "$out"/*; do
        [ "$(basename "$f")" = sha256sums.txt ] && continue
        (cd "$out" && sha256sum "$(basename "$f")") >>"$out/sha256sums.txt"
    done
}

fill_bundle_shape() { # every Sec. 7.6 name still absent gets a NOT_RUN placeholder
    local out="$1" reason="$2" n
    for n in "${BUNDLE_FILES[@]}"; do
        [ -e "$out/$n" ] || placeholder "$out/$n" "$reason"
    done
}

# resolve_nvrtc - sets NVRTC_SRC / NVRTC_VER. Runbook step 1 order: pacman
# -Q cuda, dpkg cuda-toolkit*, toolkit version.json; records which source
# answered; NEVER inferred from nvidia-smi.
resolve_nvrtc() {
    NVRTC_SRC=""
    NVRTC_VER=""
    if command -v pacman >/dev/null 2>&1 && pacman -Q cuda >/dev/null 2>&1; then
        NVRTC_SRC="pacman -Q cuda"
        NVRTC_VER=$(pacman -Q cuda 2>/dev/null)
    elif command -v dpkg-query >/dev/null 2>&1 &&
        dpkg-query -W -f='${Package} ${Version}\n' 'cuda-toolkit*' 2>/dev/null | grep -q .; then
        NVRTC_SRC="dpkg-query -W cuda-toolkit*"
        NVRTC_VER=$(dpkg-query -W -f='${Package} ${Version}\n' 'cuda-toolkit*' 2>/dev/null)
    else
        local vj
        for vj in /opt/cuda/version.json /usr/local/cuda/version.json "${CUDA_HOME:-/nonexistent}/version.json"; do
            [ -r "$vj" ] || continue
            NVRTC_SRC="$vj"
            NVRTC_VER=$(tr -d '\n' <"$vj")
            break
        done
    fi
    [ -n "$NVRTC_SRC" ]
}

# deny_hit <hostname> - 0 when the operator's deny file names this host. The
# file (RUSTILIO_GPU_HOST_DENYLIST) is operator-local, never tracked and never
# copied into a bundle (D-REV-1): one entry per line, `sha256:<hex>` of the
# hostname or a literal hostname, `#` comments allowed.
deny_hit() {
    local host_now="$1" file="${RUSTILIO_GPU_HOST_DENYLIST:-}" line hh
    [ -n "$file" ] && [ -r "$file" ] || return 1
    hh=$(sha256_of "$host_now")
    while IFS= read -r line || [ -n "$line" ]; do
        line=${line%%#*}
        line=${line//[[:space:]]/}
        [ -n "$line" ] || continue
        case "$line" in
            sha256:*) [ "${line#sha256:}" = "$hh" ] && return 0 ;;
            *) [ "$line" = "$host_now" ] && return 0 ;;
        esac
    done <"$file"
    return 1
}

# host_guard <mode> <expect_host> <expect_bdf> - FIRST, before any capture or
# device work. 0 = approved for --run, 1 = refuse (GUARD_MSG explains).
# Dry-run always returns 0 but sets GUARD/GUARD_MSG so the caller can print
# what --run would do. Nothing is implicitly approved: --run needs
# RUSTILIO_ALLOW_GPU=1 and an --expect-host/RUSTILIO_EXPECT_HOST that matches
# this host, and any deny-file match refuses unconditionally.
host_guard() {
    local mode="$1" expect_host="$2" expect_bdf="$3"
    local host_now
    host_now=$(hostname 2>/dev/null || echo unknown)
    HOST_NOW="$host_now"
    GUARD=pass
    GUARD_MSG="host allowlist ok"
    if deny_hit "$host_now"; then
        GUARD=refuse
        GUARD_MSG="host denylist match (RUSTILIO_GPU_HOST_DENYLIST): this host is explicitly not an approved GPU host"
    elif [ "$mode" = run ]; then
        if [ "${RUSTILIO_ALLOW_GPU:-}" != "1" ]; then
            GUARD=refuse
            GUARD_MSG="RUSTILIO_ALLOW_GPU=1 is not set"
        elif [ -z "$expect_host" ]; then
            GUARD=refuse
            GUARD_MSG="no allowlist host: pass --expect-host HOST or set RUSTILIO_EXPECT_HOST (nothing is implicitly approved)"
        elif [ "$host_now" != "$expect_host" ]; then
            GUARD=refuse
            GUARD_MSG="hostname allowlist mismatch: this host is not the approved host"
        elif [ -n "$expect_bdf" ] && [ ! -e "/sys/bus/pci/devices/$expect_bdf" ]; then
            GUARD=refuse
            GUARD_MSG="PCI BDF allowlist mismatch: /sys/bus/pci/devices/$expect_bdf is not present on this host"
        fi
    fi
    [ "$GUARD" = pass ]
}

print_refusal() { # $1 = the refusal reason
    {
        echo "=========================================================="
        echo "REFUSED (--run): $1"
        echo "This harness will not touch any device on this host."
        echo "Approve a host explicitly: --expect-host HOST [--expect-bdf BDF]"
        echo "and RUSTILIO_ALLOW_GPU=1. See docs/research/alternate-driver-support/."
        echo "=========================================================="
    } >&2
}

# capture_common <out> <purpose> <started> - shared environment captures
# (individually non-fatal), each scrubbed of host identity before the bundle
# closes. Callers append their own preflight rows after.
capture_common() {
    local out="$1" purpose="$2" started="$3"
    {
        echo "purpose: $purpose"
        echo "started_utc: $started"
        echo "head_sha: $(git rev-parse HEAD 2>/dev/null || echo unknown)"
        echo "branch: $(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
        # uname -a is NOT captured: it carries the hostname (redaction rule).
        echo "kernel: $(uname -r 2>/dev/null || echo unknown)"
        echo "tainted: $(cat /proc/sys/kernel/tainted 2>/dev/null || echo unknown)"
        echo "nvrtc_source: ${NVRTC_SRC:-NOT_RUN (dry-run)}"
        echo "nvrtc_version: ${NVRTC_VER:-NOT_RUN (dry-run)}"
    } >>"$out/preflight.txt"
    probe "$out/nvidia-smi-L.txt" optional nvidia-smi -L
    probe "$out/nvidia-smi-q.xml" optional nvidia-smi -q -x
    probe "$out/lsmod.txt" optional lsmod
    probe "$out/dmesg-tail.txt" optional sh -c 'dmesg | tail -n 400'
    probe "$out/hwmon.tsv" optional sh -c \
        'for h in /sys/class/hwmon/hwmon*; do n=$(cat "$h/name" 2>/dev/null) || continue; for f in "$h"/temp*_input "$h"/freq*_input; do [ -r "$f" ] && printf "%s\t%s\t%s\n" "$n" "$(basename "$f")" "$(cat "$f")"; done; done'
    for f in nvidia-smi-L.txt nvidia-smi-q.xml lsmod.txt dmesg-tail.txt hwmon.tsv; do
        scrub_file "$out/$f" "$HOST_NOW"
    done
    {
        echo "toolchain (NVRTC from toolkit metadata, never nvidia-smi):"
        echo "  source: ${NVRTC_SRC:-NOT_RUN (dry-run)}"
        echo "  version: ${NVRTC_VER:-NOT_RUN (dry-run)}"
        echo "rustc: $(rustc --version 2>/dev/null || echo MISSING)"
        echo "cargo: $(cargo --version 2>/dev/null || echo MISSING)"
    } >>"$out/toolchain.txt"
    ldconfig -p 2>/dev/null | grep -E 'libcuda\.so\.1|libnvrtc\.so' >>"$out/toolchain.txt" ||
        echo "libs: MISSING (ldconfig found no libcuda/libnvrtc)" >>"$out/toolchain.txt"
    scrub_file "$out/toolchain.txt" "$HOST_NOW"
    return 0
}
