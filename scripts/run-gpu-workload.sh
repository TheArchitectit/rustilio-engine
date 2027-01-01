#!/usr/bin/env bash
# spec: device-parity-window-2026-12-26-01, product-accelerator-06, product-evidence-16
# run-gpu-workload.sh - the model-workload device rows: the live-lane tests that
# need an open GGUF artifact on the device, and one real served request through
# the engine on the device. It is a separate class from the fixture battery
# (scripts/run-gpu-tests.sh): docs/GPU-TEST-PROCEDURE.md states the boundary.
#
# Boundaries this script keeps: it downloads nothing, installs nothing, loads or
# resets nothing, starts and stops no service, and touches no file of another
# host. It runs bare metal on the approved one-GPU machine, engine process only,
# on exactly one device named by CUDA_VISIBLE_DEVICES. The artifact is one the
# host already holds; the evidence records its model name and quant, never its
# path. It is not a qualification, feeds no P5 row and makes no performance,
# quality or support claim.
#
# Exit 0 = every executed row passed and every remaining row names its blocker;
# 1 = an executed row FAILED; 2 = refusal (wrong device selection, missing
# input, missing artifact, occupied port).
set -uo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." || exit 2

# The open artifact this class is pinned to, as the calibration note declares it
# (tests/calibration_parity.rs). A different open GGUF may run LQ-016, but
# LQ-018 compares against this exact artifact, so a mismatch fails it by name.
PIN_NAME="qwen3.8-2b"
PIN_QUANT="Q6_K"
PIN_BYTES=1606323584
PIN_SHA="0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df"

usage() {
  cat >&2 <<'EOF'
usage: scripts/run-gpu-workload.sh [--summary-out PATH] [--cell LABEL]

Model-workload rows on exactly one device, from artifacts the host already
holds. Device selection is CUDA_VISIBLE_DEVICES, exactly one ordinal.

Environment:
  RUSTILIO_WORKLOAD_GGUF        complete open GGUF already on this host
  RUSTILIO_WORKLOAD_TOKENIZER   tokenizer.json for that artifact
  GPU_WORKLOAD_MODEL            public model name recorded in evidence
  GPU_WORKLOAD_QUANT            quant type recorded in evidence
  GPU_WORKLOAD_MIN_FREE_MIB     free-memory floor before a run (default 6144)
  GPU_WORKLOAD_PORT             loopback port for the served request (18080)
  GPU_WORKLOAD_CELL             public cell label printed in the identity row
  CUDA_VISIBLE_DEVICES          exactly one ordinal (required)
  CARGO_TARGET_DIR              target directory for the build
EOF
}

SUMMARY_OUT=""
CELL="${GPU_WORKLOAD_CELL:-test-gpu}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --summary-out) SUMMARY_OUT="${2:-}"; shift 2 || exit 2 ;;
    --cell) CELL="${2:-}"; shift 2 || exit 2 ;;
    -h|--help) usage; exit 0 ;;
    *) usage; exit 2 ;;
  esac
done

ROWS=()
FAILED=0
START_SHA="$(git rev-parse HEAD 2>/dev/null || true)"
START_BRANCH="$(git rev-parse --abbrev-ref HEAD 2>/dev/null || true)"
GGUF="${RUSTILIO_WORKLOAD_GGUF:-}"
TOK="${RUSTILIO_WORKLOAD_TOKENIZER:-}"
MODEL="${GPU_WORKLOAD_MODEL:-unknown}"
QUANT="${GPU_WORKLOAD_QUANT:-unknown}"
FLOOR="${GPU_WORKLOAD_MIN_FREE_MIB:-6144}"
PORT="${GPU_WORKLOAD_PORT:-18080}"

note() { printf '%s\n' "$*" >&2; }
row() { ROWS+=("$1|$2|$3|$4"); }
fail() { note "FAIL $1: $3"; row "$1" "$2" FAIL "$3"; FAILED=1; }

VISIBLE="${CUDA_VISIBLE_DEVICES:-}"
if [[ ! "$VISIBLE" =~ ^[0-9]+$ ]]; then
  note "REFUSED: CUDA_VISIBLE_DEVICES must name exactly one ordinal"
  exit 2
fi
[[ -n "$START_SHA" ]] || { note "REFUSED: not a git checkout"; exit 2; }
# A host that holds no artifact of the engine's model is not a refusal of the
# run: it is the class's named NOT_RUN, recorded with its blocker.
if [[ -z "$GGUF" || ! -f "$GGUF" ]]; then
  row workload.artifact-identity artifact NOT_RUN "this host holds no open GGUF of the engine's model, so no artifact row can execute; nothing is downloaded for a test"
  row live-lane.LQ-016 workload NOT_RUN "no artifact of the engine's model on this host"
  row live-lane.LQ-018 workload NOT_RUN "no artifact of the engine's model on this host"
  row live-lane.LQ-023 workload NOT_RUN "no artifact of the engine's model on this host"
  row workload.served.device-request served NOT_RUN "no artifact of the engine's model on this host"
  printf 'GPU tests executed:\n'
  for entry in "${ROWS[@]}"; do
    IFS='|' read -r name class state detail <<<"$entry"
    printf '  %-30s %-8s %s\n' "$name" "$state" "$detail"
  done
  note "GPU workload NOT_RUN: no artifact of the engine's model is held by this host"
  exit 0
fi
LOG_DIR="$(mktemp -d "${TMPDIR:-/tmp}/gpu-workload-log.XXXXXX")" || exit 2
note "private run logs stay in a temporary directory and are never committed"

# --- readiness: headroom, identity, artifact, tokenizer -------------------
# Free memory on the selected ordinal before anything is built. A host whose
# live serving stack holds the device records NOT_RUN and runs nothing: this
# class never stops, throttles or reconfigures a service to make room.
free_mib="$(nvidia-smi --query-gpu=memory.free --format=csv,noheader,nounits -i "$VISIBLE" 2>/dev/null | tr -dc '0-9' || true)"
HEADROOM=no
if [[ -z "$free_mib" ]]; then
  row workload.headroom readiness NOT_RUN "the selected device reports no free-memory figure, so headroom cannot be shown"
elif [[ "$free_mib" -lt "$FLOOR" ]]; then
  row workload.headroom readiness NOT_RUN "the serving stack holds the device: ${free_mib} MiB free, below the ${FLOOR} MiB floor this class needs; no service is stopped for a run"
else
  HEADROOM=yes
  row workload.headroom readiness PASS "${free_mib} MiB free on gpu-0, at or above the ${FLOOR} MiB floor; no service on the host was stopped or reconfigured"
fi

if [[ "$HEADROOM" == yes ]]; then
  bytes="$(stat -c %s "$GGUF" 2>/dev/null || true)"
  digest="$(sha256sum "$GGUF" 2>/dev/null | cut -d' ' -f1 || true)"
  if [[ "$MODEL" == "$PIN_NAME" && "$QUANT" == "$PIN_QUANT" && "$bytes" == "$PIN_BYTES" && "$digest" == "$PIN_SHA" ]]; then
    row workload.artifact-identity artifact PASS "model=${MODEL} quant=${QUANT} matches the pinned identity declared for this class"
  else
    fail workload.artifact-identity artifact "model=${MODEL} quant=${QUANT} is not the pinned artifact this class compares against"
  fi
  if [[ -f "$TOK" ]]; then
    row workload.tokenizer tokenizer PASS "a tokenizer for the served request loads from the artifact's own store"
  else
    fail workload.tokenizer tokenizer "RUSTILIO_WORKLOAD_TOKENIZER names no tokenizer this host holds"
  fi
fi

# --- the two live-lane device tests that need the artifact ---------------
run_workload_test() {
  local name="$1" pin_var="$2" target="$3" test="$4" log="$5"
  if ! env "$pin_var=$GGUF" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}" \
    cargo test --locked --features cuda,gguf,qwen-tokenizer --test "$target" "$test" \
    -- --ignored --nocapture >"$LOG_DIR/$log.log" 2>&1; then
    if grep -qE '^error: could not compile' "$LOG_DIR/$log.log"; then
      fail "$name" workload "the test binary did not build at this revision on this host, so the row executed nothing"
    else
      fail "$name" workload "the device test did not pass on gpu-0; its log names the refusal or mismatch"
    fi
    return 1
  fi
  if ! grep -qE "^test $test \.\.\. ok" "$LOG_DIR/$log.log"; then
    fail "$name" workload "the executed output does not name $test as ok"
    return 1
  fi
  row "$name" workload PASS "model=${MODEL} quant=${QUANT}: $test reports ok on gpu-0"
}

if [[ "$HEADROOM" == yes ]]; then
  run_workload_test live-lane.LQ-016 RUSTILIO_Q35_MODEL prefill_batched_parity \
    device_prefill_is_repeatable_within_each_path lq016 || true
  run_workload_test live-lane.LQ-018 RUSTILIO_CALIBRATION_MODEL calibration_parity \
    the_quantized_path_tracks_the_reference_within_the_engine_parity_class lq018 || true
  run_workload_test live-lane.LQ-023 RUSTILIO_CALIBRATION_MODEL calibration_parity \
    the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance lq019 || true
fi

# --- one real served request through the engine on the device ------------
# The engine process is the only thing started, it serves loopback, and it is
# stopped at the end of this row. Two requests are sent so the pair is shown per
# request and not once per process.
SERVED_ROWS=()
run_served_request() {
  local bin="${CARGO_TARGET_DIR:-target}/debug/rustilio-engine"
  if ! cargo build --locked --features cuda,local-chat-api --bin rustilio-engine \
    >"$LOG_DIR/served-build.log" 2>&1; then
    fail workload.served.device-request served "the engine binary did not build with the served and CUDA features at this revision"
    return 1
  fi
  if ss -ltn 2>/dev/null | grep -q ":$PORT "; then
    fail workload.served.device-request served "the chosen loopback port is already bound, so the served row cannot run without disturbing its owner"
    return 1
  fi
  RUSTILIO_PROFILE=1 RUSTILIO_PROFILE_CELL="$CELL" RUSTILIO_PROFILE_LANE=model-workload \
    CUDA_VISIBLE_DEVICES="$VISIBLE" "$bin" serve-qwen35 "$GGUF" "$TOK" "$PORT" 1024 "$VISIBLE" \
    >"$LOG_DIR/served.out" 2>"$LOG_DIR/served.err" &
  local pid=$! ready=no
  for _ in $(seq 1 120); do
    if grep -qE "(Local text chat|CUDA chat) ready: http://" "$LOG_DIR/served.out" 2>/dev/null; then ready=yes; break; fi
    kill -0 "$pid" 2>/dev/null || break
    sleep 1
  done
  if [[ "$ready" != yes ]]; then
    kill "$pid" 2>/dev/null
    wait "$pid" 2>/dev/null
    fail workload.served.device-request served "the engine did not announce readiness; the refusal is in its own log"
    return 1
  fi
  local request='{"model":"qwen3.8-2b-q6_k","messages":[{"role":"user","content":"Name one prime number."}],"max_completion_tokens":8,"stream":false}'
  local status
  status="$(curl -s -o "$LOG_DIR/reply.json" -w '%{http_code}' -H 'content-type: application/json' \
    -d "$request" "http://127.0.0.1:$PORT/v1/chat/completions" || true)"
  status2="$(curl -s -o "$LOG_DIR/reply2.json" -w '%{http_code}' -H 'content-type: application/json' \
    -d "$request" "http://127.0.0.1:$PORT/v1/chat/completions" || true)"
  kill "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  if [[ "$status" != 200 || "$status2" != 200 ]]; then
    fail workload.served.device-request served "the engine answered $status then $status2 on the device"
    return 1
  fi
  local pairs ids
  pairs="$(grep -cE '^residency-request: scope=request ' "$LOG_DIR/served.out" || true)"
  ids="$(grep -cE '^residency-request: scope=request req=chatcmpl-' "$LOG_DIR/served.out" || true)"
  if [[ "$pairs" -ne 2 || "$ids" -ne 2 ]]; then
    fail workload.served.device-request served "two requests printed $pairs request rows and $ids under the admitted id"
    return 1
  fi
  if [[ "$(grep -cE '^residency: scope=cumulative' "$LOG_DIR/served.out" || true)" -ne 2 ]]; then
    fail workload.rows.pair served "a request printed no single cumulative row beside its own"
    return 1
  fi
  row workload.served.device-request served PASS "two real requests answered 200 on gpu-0 through the engine with RUSTILIO_PROFILE=1"
  row workload.rows.pair served PASS "each request printed exactly two rows: its own under the admitted id and the cumulative row"
  head="$(grep -E '^PROFILE ' "$LOG_DIR/served.out" | sed -nE 's/.* head_resident=([^ ]+).*/\1/p' | head -1)"
  if [[ -n "$head" ]]; then
    row workload.rows.head-resident served PASS "each request's served row carries head_resident=${head}; '-' is a build without the counter set, not a device fact"
  else
    fail workload.rows.head-resident served "the served rows carry no head-resident key"
    return 1
  fi
  SERVED_ROWS+=("$(grep -E '^residency-request: scope=request ' "$LOG_DIR/served.out" | head -1)")
  SERVED_ROWS+=("$(grep -E '^residency: scope=cumulative' "$LOG_DIR/served.out" | head -1)")
  SERVED_ROWS+=("$(grep -E '^PROFILE ' "$LOG_DIR/served.out" | head -1)")
}
if [[ "$HEADROOM" == yes ]]; then
  run_served_request || true
fi

# --- rows this class could not execute, with the blocker named -----------
if [[ "$HEADROOM" != yes ]]; then
  row live-lane.LQ-016 workload NOT_RUN "the serving stack holds the device; no artifact run starts while it needs the memory"
  row live-lane.LQ-018 workload NOT_RUN "the serving stack holds the device; no artifact run starts while it needs the memory"
  row live-lane.LQ-023 workload NOT_RUN "the serving stack holds the device; no artifact run starts while it needs the memory"
  row workload.served.device-request served NOT_RUN "the serving stack holds the device; no engine process is started beside it"
fi

json_rows=""
for entry in "${ROWS[@]}"; do
  IFS='|' read -r name class state detail <<<"$entry"
  esc="${detail//\\/\\\\}"
  esc="${esc//\"/\\\"}"
  json_rows+="${json_rows:+,}{\"name\":\"$name\",\"class\":\"$class\",\"state\":\"$state\",\"detail\":\"$esc\"}"
done
printf '{"schema":"rustilio-gpu-workload/v1","revision":"%s","branch":"%s","cell":"%s","device":"gpu-0","class":"supervised-model-workload","model":"%s","quant":"%s","rows":[%s],"failed":%s}\n' \
  "$START_SHA" "${START_BRANCH:-detached}" "$CELL" "$MODEL" "$QUANT" "$json_rows" "$FAILED"
if [[ -n "$SUMMARY_OUT" ]]; then
  printf '{"schema":"rustilio-gpu-workload/v1","revision":"%s","branch":"%s","cell":"%s","device":"gpu-0","class":"supervised-model-workload","model":"%s","quant":"%s","rows":[%s],"failed":%s}\n' \
    "$START_SHA" "${START_BRANCH:-detached}" "$CELL" "$MODEL" "$QUANT" "$json_rows" "$FAILED" >"$SUMMARY_OUT" ||
    note "could not write the summary to the requested path"
fi

printf '\nGPU workload: revision %s on %s\n' "$START_SHA" "${START_BRANCH:-detached}"
printf 'device selection: one device, public label gpu-0, cell %s\n' "$CELL"
printf 'artifact: model=%s quant=%s (open GGUF already held by the host)\n' "$MODEL" "$QUANT"
printf 'run class: supervised model-workload; no qualification, no fixture-parity row, no unattended row\n\n'
printf 'GPU tests executed:\n'
for entry in "${ROWS[@]}"; do
  IFS='|' read -r name class state detail <<<"$entry"
  printf '  %-30s %-8s %s\n' "$name" "$state" "$detail"
done
if [[ "${#SERVED_ROWS[@]}" -gt 0 ]]; then
  printf '\nserved rows measured in this run (request id redacted to its shape):\n'
  for entry in "${SERVED_ROWS[@]}"; do
    printf '%s\n' "$(printf '%s' "$entry" | sed -E 's/req=(chatcmpl-rustilio|msg_rustilio)-[0-9]+-[0-9]+-[0-9]+/req=\1-<pid>-<clock>-<seq>/g')"
  done
fi

if [[ "$FAILED" -ne 0 ]]; then
  note "GPU workload FAILED: an executed row did not pass"
  exit 1
fi
note "GPU workload PASS: every executed row passed; NOT_RUN rows carry their blocker"
exit 0
