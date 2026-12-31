#!/usr/bin/env bash
# Install the engine into a versioned prefix and manage its user service.
#
#   scripts/install-engine.sh [--prefix DIR] [--version NAME] [--no-service]
#
# Environment overrides for tests:
#   RUSTILIO_HOME       target home (default $HOME)
#   RUSTILIO_SKIP_SYSTEMCTL=1  write files only; do not call systemctl
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

PREFIX_ROOT="${RUSTILIO_HOME:-$HOME}/.local/lib/rustilio"
BIN_LINK="${RUSTILIO_HOME:-$HOME}/.local/bin/rustilio-engine"
CONFIG_DIR="${RUSTILIO_HOME:-$HOME}/.config/rustilio"
UNIT_DIR="${RUSTILIO_HOME:-$HOME}/.config/systemd/user"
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
install -m 0755 "$BIN" "$DEST/rustilio-engine"

# Keep the previous link target so a failed health check can roll back.
previous=""
if [[ -L $BIN_LINK ]]; then previous=$(readlink -f "$BIN_LINK" || true); fi
ln -sfn "$DEST/rustilio-engine" "$BIN_LINK"

if [[ ! -f $CONFIG_DIR/engine.env ]]; then
  install -m 0644 scripts/engine.env.example "$CONFIG_DIR/engine.env"
  echo "install: wrote $CONFIG_DIR/engine.env — edit it before starting the service"
fi
if [[ ! -f $CONFIG_DIR/chat.json ]]; then
  install -m 0644 scripts/chat.json.example "$CONFIG_DIR/chat.json"
  echo "install: wrote $CONFIG_DIR/chat.json — context, max_new and kv_type"
fi
sed "s#@BIN_LINK@#$BIN_LINK#g" scripts/rustilio-engine.service.in > "$UNIT_DIR/rustilio-engine.service"

if [[ $USE_SERVICE == 0 || ${RUSTILIO_SKIP_SYSTEMCTL:-0} == 1 ]]; then
  echo "install: files written; service not started"
  exit 0
fi

systemctl --user daemon-reload
systemctl --user enable rustilio-engine.service >/dev/null
# Stop first so a stale process from an older version cannot hold the port.
systemctl --user stop rustilio-engine.service 2>/dev/null || true
# Only processes running from this prefix are ours to stop.
for pid in $(pgrep -f "$PREFIX_ROOT/.*/rustilio-engine" 2>/dev/null || true); do
  kill "$pid" 2>/dev/null || true
done
systemctl --user start rustilio-engine.service

port=$(sed -n 's/^RUSTILIO_PORT=//p' "$CONFIG_DIR/engine.env" | tail -1)
port=${port:-8090}
for _ in $(seq 1 60); do
  if curl -s --noproxy '*' -m 2 "http://127.0.0.1:$port/v1/models" >/dev/null 2>&1; then
    echo "install: service is answering on 127.0.0.1:$port"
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
