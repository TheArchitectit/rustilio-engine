#!/usr/bin/env bash
# claim-set.sh: same interface as before, now backed by the shared slice ledger.
# Usage: scripts/claim-set.sh <SET-ID|SL-ID> --agent <id> [--operator <login>] [--base <ref>] [--slug <slug>]
set -euo pipefail
SET_ID="" AGENT="" OPERATOR="" BASE="origin/research/alternate-driver-support" SLUG=""
while [ $# -gt 0 ]; do
  case "$1" in
    --agent) AGENT="$2"; shift 2 ;;
    --operator) OPERATOR="$2"; shift 2 ;;
    --base) BASE="$2"; shift 2 ;;
    --slug) SLUG="$2"; shift 2 ;;
    *) SET_ID="$1"; shift ;;
  esac
done
[ -n "$SET_ID" ] && [ -n "$AGENT" ] || { echo "need <SET-ID> --agent <id>" >&2; exit 2; }
cd "$(git rev-parse --show-toplevel)"
git fetch --quiet origin
tool="$(mktemp)"; trap 'rm -f "$tool"' EXIT
git show origin/main:scripts/slice_ledger.py > "$tool"
python3 -B "$tool" claim "$SET_ID" --agent "$AGENT" ${OPERATOR:+--operator "$OPERATOR"}
[ -n "$SLUG" ] || SLUG="$(printf '%s' "$SET_ID" | tr '[:upper:]' '[:lower:]' | tr -d '.')"
git show-ref --verify --quiet "refs/heads/work/$SLUG" && git switch "work/$SLUG" || git switch -c "work/$SLUG" --no-track "$BASE"
