#!/usr/bin/env bash
# spec: device-parity-window-2026-12-26-01, product-accelerator-06, product-accelerator-05, product-accelerator-15
# run-gpu-tests.sh - the acceptance GPU battery: a supervised, bare-metal,
# single-GPU fixture-parity device-lane check on the pre-provisioned vendor
# driver, the device-gated cargo tests this checkout can execute, and the
# residency row-format check in the CUDA build. It is NOT a qualification, a
# model-workload or an unattended run and it feeds no P5 row:
# docs/GPU-TEST-PROCEDURE.md states the class, the boundary and the evidence
# format.
#
# Exit 0 = every executed check passed and every row that could not run carries
# a named blocker; 1 = an executed check FAILED; 2 = refusal (wrong device
# selection, missing checkout or input, or nothing to run). A refusal is never a
# pass.
#
# Boundaries this script keeps: it installs, loads, unloads or resets nothing,
# it crosses no power state, it downloads nothing, and it records no model run
# and no performance number. The engine's own identity line is redacted to the
# public label before it is printed, so no device name, serial, ordinal of a
# shared host or topology reaches the evidence.
set -uo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." || exit 2

usage() {
  cat >&2 <<'EOF'
usage: scripts/run-gpu-tests.sh [--summary-out PATH] [--cell LABEL]

Runs the acceptance GPU battery on exactly one device. The device is selected by
CUDA_VISIBLE_DEVICES, which must name a single ordinal (default 0); the battery
labels it gpu-0 and never records its name, serial or topology.

Environment:
  CUDA_VISIBLE_DEVICES  exactly one ordinal (default 0); "0,1" is refused
  GPU_TEST_CELL         public cell label printed in the identity row
  CARGO_TARGET_DIR      target directory for the build (a fresh one is best)
  CARGO_BUILD_JOBS      keep this low on a host that shares its disk

Run it wrapped, as one rebuild (CONTRIBUTING.md "Before every rebuild"):
  python3 -B scripts/rebuild.py -- bash scripts/run-gpu-tests.sh
EOF
}

SUMMARY_OUT=""
CELL="${GPU_TEST_CELL:-test-gpu}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --summary-out) SUMMARY_OUT="${2:-}"; shift 2 || exit 2 ;;
    --cell) CELL="${2:-}"; shift 2 || exit 2 ;;
    -h|--help) usage; exit 0 ;;
    *) usage; exit 2 ;;
  esac
done

ROWS=()   # "name|class|state|detail" for every battery row
FAILED=0
START_SHA="$(git rev-parse HEAD 2>/dev/null || true)"
START_BRANCH="$(git rev-parse --abbrev-ref HEAD 2>/dev/null || true)"

note() { printf '%s\n' "$*" >&2; }
row() { ROWS+=("$1|$2|$3|$4"); }
fail() { note "FAIL $1: $3"; row "$1" "$2" FAIL "$3"; FAILED=1; }

# --- device selection: exactly one, or nothing runs ------------------------
VISIBLE="${CUDA_VISIBLE_DEVICES:-0}"
if [[ ! "$VISIBLE" =~ ^[0-9]+$ ]]; then
  note "REFUSED: CUDA_VISIBLE_DEVICES must name exactly one ordinal"
  exit 2
fi
export CUDA_VISIBLE_DEVICES="$VISIBLE"

if [[ -z "$START_SHA" ]]; then
  note "REFUSED: not a git checkout, so the run cannot be recorded against a revision"
  exit 2
fi

LOG_DIR="$(mktemp -d "${TMPDIR:-/tmp}/gpu-battery-log.XXXXXX")" || exit 2
note "private run logs stay in a temporary directory and are never committed"

build() {
  local name="$1"
  shift
  "$@" >"$LOG_DIR/$name.log" 2>&1
}

# --- readiness record (owner ruling, device-parity-window-2026-12-26) -----
# Recorded whether or not it passes: a readiness row that cannot be satisfied is
# a named NOT_RUN, never a silent skip. This script changes none of it.
readiness() {
  if compgen -G "/dev/nvidia[0-9]*" >/dev/null; then
    row readiness.device-node readiness PASS "the vendor device node is present; the driver is used as provisioned"
  else
    row readiness.device-node readiness NOT_RUN "no vendor device node is present, so no supervised device-lane run can start"
  fi
  if [[ -e /dev/watchdog0 || -e /dev/watchdog ]]; then
    row readiness.watchdog readiness PASS "a watchdog device node is present"
  else
    row readiness.watchdog readiness NOT_RUN "no watchdog device node is present; the class requires one before a device-lane run"
  fi
  if [[ "$(ss -ltn 2>/dev/null | grep -cE ':(11434|1234|8000|8080) ' || true)" -eq 0 ]]; then
    row readiness.model-server-ports readiness PASS "no model-server port is bound"
  else
    row readiness.model-server-ports readiness NOT_RUN "a model server is bound on the host; it must be stopped by its owner before a device-lane run, which changes no host state"
  fi
  row readiness.page-cache readiness NOT_RUN "dropping the page cache needs root and changes host state outside this class; the battery measures no timing, so cache warmth cannot bias a parity result"
  if [[ -z "$(git status --porcelain 2>/dev/null)" ]]; then
    row readiness.clean-tree readiness PASS "the checkout is clean before the build"
  else
    row readiness.clean-tree readiness NOT_RUN "the checkout has uncommitted or untracked files, so the result cannot be attributed to the recorded revision"
  fi
}
readiness

BIN="${CARGO_TARGET_DIR:-target}/debug/rustilio-engine"

# --- build once: the CUDA binary every executed row runs ------------------
if ! build build cargo build --locked --features cuda --bin rustilio-engine; then
  fail build.cuda-binary build "the engine binary did not build with --features cuda at this revision; no row below can execute"
  note "GPU battery FAILED at the build; the remaining rows are not reported as green"
  exit 1
fi
row build.cuda-binary build PASS "the engine binary builds with --features cuda at this revision"

# --- row 1: the three integer fixtures through the CLI, both backends -----
# The acceptance finding names `cargo run -- run cuda <fixture>`, so the battery
# runs that invocation by name and compares the CUDA payload with the CPU
# oracle's payload for the same fixture: tokens and stop must be equal.
run_fixture_parity() {
  local fixture cpu_out cuda_out
  for fixture in bigram residual contextual; do
    if ! cpu_out="$(timeout 300 "$BIN" run cpu "$fixture" 2>/dev/null)"; then
      fail "fixtures.cpu.$fixture" fixtures "the CPU oracle invocation did not execute"
      return 1
    fi
    if ! cuda_out="$(timeout 600 "$BIN" run cuda "$fixture" 2>"$LOG_DIR/cli-$fixture.err")"; then
      fail "fixtures.cuda.$fixture" fixtures "the CUDA invocation did not execute on gpu-0"
      return 1
    fi
    if [[ "${cpu_out#backend=cpu }" == "${cuda_out#backend=cuda }" ]]; then
      row "fixtures.cuda.$fixture" fixtures PASS "tokens and stop match the CPU oracle: ${cuda_out#backend=cuda }"
    else
      fail "fixtures.cuda.$fixture" fixtures "CUDA ${cuda_out#backend=cuda } differs from the CPU oracle ${cpu_out#backend=cpu }"
      return 1
    fi
  done
}
run_fixture_parity || FAILED=1

# --- row 2: the stock fixture gate (logits deltas and generation) --------
# check-cuda compares every prepared fixture's logits and generation, the FP32
# and resident matvecs and the resident activation widths against the in-process
# CPU oracle, and ends with one exact parity line. A run without that line is a
# FAIL, never a boundary pass.
run_check_cuda() {
  local out parity identity
  if ! out="$(timeout 1800 "$BIN" check-cuda 0 2>"$LOG_DIR/check-cuda.err")"; then
    fail check-cuda gate "check-cuda did not execute on gpu-0, so the fixture gate did not run"
    return 1
  fi
  printf '%s\n' "$out" | sed -E 's/^(CUDA) device ([0-9]+): [^,]*, /\1 gpu-0 cell='"$CELL"' /' >"$LOG_DIR/check-cuda.rows"
  identity="$(grep -E '^CUDA gpu-0 cell=' "$LOG_DIR/check-cuda.rows" | head -1)"
  if [[ -n "$identity" ]]; then
    row device.identity identity PASS "$identity"
  else
    row device.identity identity NOT_RUN "the engine printed no readable identity line; ordinal, capability, driver kind and NVRTC generation are unrecorded"
  fi
  parity="$(printf '%s\n' "$out" | grep -cE '^CUDA parity PASS' || true)"
  if [[ "$parity" -eq 1 ]]; then
    row check-cuda gate PASS "the stock fixture gate printed its exact parity line"
  else
    fail check-cuda gate "check-cuda ran but printed no exact parity line"
    return 1
  fi
}
run_check_cuda || FAILED=1

# --- row 3: device-gated cargo tests that execute on the device ----------
run_device_tests() {
  if ! build device-tests cargo test --locked --features cuda,gguf --lib packed_q6k -- --ignored; then
    fail live-lane.LQ-009-and-LQ-010 device-tests "the device-gated packed Q6_K tests did not pass on gpu-0"
    return 1
  fi
  if grep -q '^test cuda::tests::packed_q6k_rows_match_the_cpu_reference \.\.\. ok' "$LOG_DIR/device-tests.log" &&
    grep -q '^test cuda::tests::packed_q6k_split_reduction_is_repeatable \.\.\. ok' "$LOG_DIR/device-tests.log"; then
    row live-lane.LQ-009 device-tests PASS "packed Q6_K rows match the CPU reference on gpu-0"
    row live-lane.LQ-010 device-tests PASS "the split Q6_K reduction is bitwise repeatable on gpu-0"
  else
    fail live-lane.LQ-009-and-LQ-010 device-tests "the executed output does not name both device tests"
    return 1
  fi
}
run_device_tests || FAILED=1

# --- row 4: the residency rows keep their format in the CUDA build ------
# The served reporter runs here in the CUDA build with RUSTILIO_PROFILE=1. This
# is a ROW-FORMAT check and dispatches no device work; it proves the pair's key
# order and the cumulative row's shape. Whether the request row's key is the
# admitted id or the placeholder is a property of the revision, so the battery
# detects the request-id join and asserts the matching contract instead of
# failing a pre-join revision for a row it could not print.
run_row_format() {
  local join=no pairs served
  if grep -q 'pub fn request_id(' src/local_chat_api/served.rs 2>/dev/null; then
    join=yes
  fi
  if ! RUSTILIO_PROFILE=1 build rows cargo test --locked --features cuda,local-chat-api --lib local_chat_api::served::tests -- --nocapture; then
    fail rows.residency-format rows "the served row tests did not execute in the CUDA build"
    return 1
  fi
  pairs="$(grep -E '^residency-request: scope=request req=' "$LOG_DIR/rows.log" || true)"
  if [[ -z "$pairs" ]]; then
    fail rows.residency-format rows "no residency-request row was printed with recording on"
    return 1
  fi
  if ! printf '%s\n' "$pairs" | grep -qE ' window_bytes=[0-9]+ read_ahead_bytes=[0-9]+$'; then
    fail rows.residency-format rows "a residency-request row does not end with the declared keys"
    return 1
  fi
  if grep -E '^residency: scope=cumulative' "$LOG_DIR/rows.log" | grep -q 'req='; then
    fail rows.residency-format rows "the cumulative row carries a req key"
    return 1
  fi
  row rows.residency-format rows PASS "the pair keeps the declared key order and the cumulative row carries no req key"
  if [[ "$join" == yes ]]; then
    if ! RUSTILIO_PROFILE=1 build reqid cargo test --locked --features cuda,local-chat-api --test reqid_join -- --nocapture; then
      fail rows.request-id-join rows "the request-id join tests did not execute in the CUDA build"
      return 1
    fi
    served="$(grep -E '^residency-request: scope=request req=(chatcmpl|msg)' "$LOG_DIR/reqid.log" || true)"
    if [[ -z "$served" ]]; then
      fail rows.request-id-join rows "no served request row carried a real request id"
      return 1
    fi
    if printf '%s\n' "$served" | grep -q ' req=- '; then
      fail rows.request-id-join rows "a served request row still printed the placeholder"
      return 1
    fi
    row rows.request-id-join rows PASS "a served request row carries the admitted id (chatcmpl-… or msg_…), never the placeholder"
    SERVED_ROW="$(printf '%s\n' "$served" | head -1 | sed -E 's/(chatcmpl-rustilio|msg_rustilio)-[0-9]+-[0-9]+-[0-9]+/\1-<pid>-<clock>-<seq>/g')"
  else
    row rows.request-id-join rows NOT_RUN "this revision predates the request-id join, so its served row carries the placeholder by design"
  fi
}
run_row_format || FAILED=1

# --- rows this class cannot execute, with the blocker named --------------
row live-lane.LQ-016 device-tests NOT_RUN "needs the pinned Qwen3.8 Q6_K artifact and a device; a model-workload run is outside the supervised fixture-parity class"
row live-lane.LQ-018 device-tests NOT_RUN "needs the pinned Qwen3.8 Q6_K artifact; a model run is outside the supervised fixture-parity class"
row served.device-request rows NOT_RUN "a served request on the device needs the pinned model artifact and is a model-workload run, a separate class"
row model-workload.gpu not-run NOT_RUN "no real-weight GPU run executes here: this host holds no pinned open GGUF artifact for the engine and the battery downloads nothing"

# --- summary and evidence -------------------------------------------------
json_rows=""
for entry in "${ROWS[@]}"; do
  IFS='|' read -r name class state detail <<<"$entry"
  esc="${detail//\\/\\\\}"
  esc="${esc//\"/\\\"}"
  json_rows+="${json_rows:+,}{\"name\":\"$name\",\"class\":\"$class\",\"state\":\"$state\",\"detail\":\"$esc\"}"
done
printf '{"schema":"rustilio-gpu-battery/v1","revision":"%s","branch":"%s","cell":"%s","device":"gpu-0","class":"supervised-fixture-parity-device-lane","rows":[%s],"failed":%s}\n' \
  "$START_SHA" "${START_BRANCH:-detached}" "$CELL" "$json_rows" "$FAILED"
if [[ -n "$SUMMARY_OUT" ]]; then
  printf '{"schema":"rustilio-gpu-battery/v1","revision":"%s","branch":"%s","cell":"%s","device":"gpu-0","class":"supervised-fixture-parity-device-lane","rows":[%s],"failed":%s}\n' \
    "$START_SHA" "${START_BRANCH:-detached}" "$CELL" "$json_rows" "$FAILED" >"$SUMMARY_OUT" ||
    note "could not write the summary to the requested path"
fi

printf '\nGPU battery: revision %s on %s\n' "$START_SHA" "${START_BRANCH:-detached}"
printf 'device selection: one device, public label gpu-0, cell %s\n' "$CELL"
printf 'run class: supervised fixture-parity device-lane check; no qualification, model-workload or unattended row\n\n'
printf 'GPU tests executed:\n'
for entry in "${ROWS[@]}"; do
  IFS='|' read -r name class state detail <<<"$entry"
  printf '  %-28s %-8s %s\n' "$name" "$state" "$detail"
done
printf '\nreadiness record:\n'
for entry in "${ROWS[@]}"; do
  IFS='|' read -r name class state detail <<<"$entry"
  [[ "$class" == readiness ]] && printf '  %-28s %-8s %s\n' "$name" "$state" "$detail"
done
if [[ -n "${SERVED_ROW:-}" ]]; then
  printf '\nresidency-request row measured in this run (id redacted to its shape):\n%s\n' "$SERVED_ROW"
fi

if [[ "$FAILED" -ne 0 ]]; then
  note "GPU battery FAILED: an executed check did not pass"
  exit 1
fi
note "GPU battery PASS: every executed check passed; NOT_RUN rows carry their blocker"
exit 0
