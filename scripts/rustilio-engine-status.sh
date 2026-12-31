#!/usr/bin/env bash
# Show the managed engine service and its endpoint.
set -u
CONFIG="$HOME/.config/rustilio/engine.env"
if [[ -r $CONFIG ]]; then
  set -a
  # shellcheck disable=SC1091
  . "$CONFIG"
  set +a
fi
port=${RUSTILIO_PORT:-8090}
systemctl --user --no-pager --full status rustilio-engine.service 2>&1 | head -12
echo "---"
curl -s --noproxy '*' -m 3 "http://127.0.0.1:$port/v1/models" || echo "no answer on 127.0.0.1:$port"