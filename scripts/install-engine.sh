#!/usr/bin/env bash
# spec: product-release-08
# Install the engine into a versioned prefix and manage its user service.
#
#   scripts/install-engine.sh [--prefix DIR] [--version NAME] [--no-service]
#
# Environment overrides for tests:
#   RUSTILIO_HOME       target home (default $HOME)
#   RUSTILIO_BIN        binary to install (default target/release/rustilio-engine)
#   RUSTILIO_SKIP_SYSTEMCTL=1  write files only; do not call systemctl
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

HOME_DIR=${RUSTILIO_HOME:-$HOME}
PREFIX_ROOT="$HOME_DIR/.local/lib/rustilio"
BIN_LINK="$HOME_DIR/.local/bin/rustilio-engine"
CONFIG_DIR="$HOME_DIR/.config/rustilio"
UNIT_DIR="$HOME_DIR/.config/systemd/user"
VERSION=""
USE_SERVICE=1
while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX_ROOT=$2; shift 2 ;;
    --version) VERSION=$2; shift 2 ;;
    --no-service) USE_SERVICE=0; shift ;;
    *) echo "usage: $0 [--prefix DIR] [--version NAME] [--no-service]" >&2; exit 2 ;;
  esac
done

BIN=${RUSTILIO_BIN:-target/release/rustilio-engine}
[[ -x $BIN ]] || { echo "install: build $BIN first (cargo build --release --features served-reference-path)" >&2; exit 1; }
VERSION=${VERSION:-$(git rev-parse --short HEAD 2>/dev/null || date +%Y%m%d%H%M%S)}
DEST="$PREFIX_ROOT/$VERSION"
mkdir -p "$DEST" "$CONFIG_DIR" "$UNIT_DIR" "$(dirname "$BIN_LINK")"

# Write beside the destination and rename, so re-installing the version that is
# currently running cannot fail with "text file busy".
install -m 0755 "$BIN" "$DEST/rustilio-engine.new"
mv -f "$DEST/rustilio-engine.new" "$DEST/rustilio-engine"

# Keep the previous link target so a failed health check can roll back.
previous=""
if [[ -L $BIN_LINK ]]; then previous=$(readlink -f "$BIN_LINK" || true); fi
ln -sfn "$DEST/rustilio-engine" "$BIN_LINK"

new_config=0
if [[ ! -f $CONFIG_DIR/engine.env ]]; then
  install -m 0644 scripts/engine.env.example "$CONFIG_DIR/engine.env"
  new_config=1
  echo "install: wrote $CONFIG_DIR/engine.env — edit it before starting the service"
fi
if [[ ! -f $CONFIG_DIR/chat.json ]]; then
  install -m 0644 scripts/chat.json.example "$CONFIG_DIR/chat.json"
  new_config=1
  echo "install: wrote $CONFIG_DIR/chat.json — context, max_new and kv_type"
fi
unit=$(<scripts/rustilio-engine.service.in)
unit=${unit//__BIN_LINK__/$BIN_LINK}
printf '%s\n' "$unit" > "$UNIT_DIR/rustilio-engine.service"

if [[ $USE_SERVICE == 0 || ${RUSTILIO_SKIP_SYSTEMCTL:-0} == 1 ]]; then
  echo "install: files written; service not started"
  exit 0
fi

systemctl --user daemon-reload
systemctl --user enable rustilio-engine.service >/dev/null
if [[ $new_config == 1 ]]; then
  echo "install: service enabled but not started; edit $CONFIG_DIR/engine.env and $CONFIG_DIR/chat.json, then run: systemctl --user start rustilio-engine"
  exit 0
fi

# Refuse a missing or invalid setting before the service manager sees it, and
# name it. The unit repeats these checks for a direct `systemctl start`.
set -a
# shellcheck disable=SC1091
. "$CONFIG_DIR/engine.env"
set +a
invalid=0
for name in RUSTILIO_MODEL RUSTILIO_TOKENIZER; do
  value=${!name:-}
  if [[ -z $value || ! -r $value ]]; then
    echo "install: $name is missing or unreadable in $CONFIG_DIR/engine.env" >&2
    invalid=1
  fi
done
if [[ ! ${RUSTILIO_PORT:-} =~ ^[0-9]+$ ]] || (( ${RUSTILIO_PORT:-0} < 1 || ${RUSTILIO_PORT:-0} > 65535 )); then
  echo "install: RUSTILIO_PORT must be a number from 1 to 65535" >&2
  invalid=1
fi
if [[ ! ${RUSTILIO_DEVICE:-} =~ ^[0-9]+$ ]]; then
  echo "install: RUSTILIO_DEVICE must be a non-negative number" >&2
  invalid=1
fi
if [[ ! ${RUSTILIO_CLI_CONTEXT:-} =~ ^[0-9]+$ ]] || (( ${RUSTILIO_CLI_CONTEXT:-0} < 1 )); then
  echo "install: RUSTILIO_CLI_CONTEXT must be a positive number" >&2
  invalid=1
fi
if [[ ! -r $CONFIG_DIR/chat.json ]]; then
  echo "install: $CONFIG_DIR/chat.json is missing or unreadable" >&2
  invalid=1
fi
if [[ $invalid == 1 ]]; then
  echo "install: fix the configuration; the service was not started" >&2
  exit 1
fi

# Stop first so a stale process from an older version cannot hold the port.
systemctl --user stop rustilio-engine.service 2>/dev/null || true
# Only processes whose executable lives in this prefix are ours to stop.
pids=()
for pid in $(pgrep -f 'rustilio-engine serve-qwen35' 2>/dev/null || true); do
  exe=$(readlink -f "/proc/$pid/exe" 2>/dev/null || true)
  case "$exe" in
    "$PREFIX_ROOT"/*/rustilio-engine) pids+=("$pid") ;;
  esac
done
for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
for _ in $(seq 1 25); do
  alive=0
  for pid in "${pids[@]}"; do
    if kill -0 "$pid" 2>/dev/null; then alive=1; fi
  done
  [[ $alive == 0 ]] && break
  sleep 0.2
done
systemctl --user start rustilio-engine.service

port=$RUSTILIO_PORT
for _ in $(seq 1 60); do
  if curl -s --noproxy '*' -m 2 "http://127.0.0.1:$port/v1/models" >/dev/null 2>&1; then
    echo "install: service is answering on 127.0.0.1:$port"
    echo "install: settings page is at http://127.0.0.1:$port/settings"
    exit 0
  fi
  sleep 1
done

echo "install: service did not answer on 127.0.0.1:$port" >&2
if [[ -n $previous ]]; then
  ln -sfn "$previous" "$BIN_LINK"
  systemctl --user restart rustilio-engine.service || true
  echo "install: rolled back to $previous" >&2
fi
exit 1