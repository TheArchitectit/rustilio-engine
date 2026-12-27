#!/usr/bin/env bash
# claim-set.sh — claim an openspec work set and create its work branch.
#
# Usage: scripts/claim-set.sh <SET-ID> --agent <id> [--operator <login>]
#                            [--base <ref>] [--slug <branch-slug>]
#
# Creates openspec/claims/<SET-ID>.<claim-id>.json and the branch
# work/<slug> from <base>. Commit and push the claim record before any other
# change so the other agents can see the claim.
set -euo pipefail

SET_ID=""
AGENT=""
OPERATOR=""
BASE="research/alternate-driver-support"
SLUG=""

usage() {
  sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
  case "$1" in
    --agent)   AGENT="$2"; shift 2 ;;
    --operator) OPERATOR="$2"; shift 2 ;;
    --base)    BASE="$2"; shift 2 ;;
    --slug)    SLUG="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) if [ -z "$SET_ID" ]; then SET_ID="$1"; shift; else usage; exit 2; fi ;;
  esac
done

[ -n "$SET_ID" ] || { usage; exit 2; }
[ -n "$AGENT" ]  || { echo "claim-set: need --agent <id>" >&2; exit 2; }

ROOT="$(git rev-parse --show-toplevel 2>/dev/null)" || {
  echo "claim-set: run inside a clone" >&2; exit 2; }
cd "$ROOT"

SETS="openspec/changes/local-inference-2026/sets.md"
[ -f "$SETS" ] || { echo "claim-set: missing $SETS" >&2; exit 2; }
grep -q "^| $SET_ID |" "$SETS" || {
  echo "claim-set: no set $SET_ID in $SETS" >&2; exit 2; }

CLAIMS="openspec/claims"
mkdir -p "$CLAIMS"
for f in "$CLAIMS"/*.json; do
  [ -e "$f" ] || continue
  if grep -q "\"set\": \"$SET_ID\"" "$f"; then
    echo "claim-set: $SET_ID is already claimed in $f" >&2
    exit 2
  fi
done

[ -n "$SLUG" ] || SLUG="$(printf '%s' "$SET_ID" | tr '[:upper:]' '[:lower:]' | tr -d '.')"
BRANCH="work/${SLUG}"
CLAIM_ID="claim-$(date -u +%Y%m%dT%H%M%SZ)"
CLAIM="$CLAIMS/${SET_ID}.${CLAIM_ID}.json"

python3 - "$CLAIM" "$SET_ID" "$CLAIM_ID" "$AGENT" "$OPERATOR" "$BRANCH" "$BASE" <<'PY'
import datetime, json, sys
path, set_id, claim_id, agent, operator, branch, base = sys.argv[1:]
record = {
    "set": set_id,
    "claim_id": claim_id,
    "agent": agent,
    "operator": operator or None,
    "branch": branch,
    "base": base,
    "started_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "status": "claimed",
    "blocker": None,
    "reviewer": None,
    "reviewer_note": None,
    "evidence": [],
    "notes": "",
}
with open(path, "w", encoding="utf-8") as fh:
    json.dump(record, fh, indent=2)
    fh.write("\n")
PY

if git show-ref --verify --quiet "refs/heads/$BRANCH"; then
  git switch "$BRANCH"
else
  git switch -c "$BRANCH" "$BASE"
fi

echo "claimed $SET_ID"
echo "  claim:  $CLAIM"
echo "  branch: $BRANCH (from $BASE)"
echo "next: commit and push the claim record first, then follow the set brief."
