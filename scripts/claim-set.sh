#!/usr/bin/env bash
# claim-set.sh: same interface as before, now backed by the shared slice ledger.
# Usage: scripts/claim-set.sh <SET-ID|SL-ID> --agent <id> [--operator <login>] [--base origin/main] [--slug <slug>]
set -euo pipefail
SET_ID="" AGENT="" OPERATOR="" BASE="origin/main" SLUG=""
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
[ "$BASE" = origin/main ] || { echo 'only --base origin/main is supported' >&2; exit 2; }
[ -n "$SLUG" ] || SLUG="$(printf '%s' "$SET_ID" | tr '[:upper:]' '[:lower:]' | tr -d '.')"
branch="work/$SLUG"
git check-ref-format --branch "$branch" >/dev/null
if git show-ref --verify --quiet "refs/heads/$branch"; then
  echo "$branch already exists; use a new --slug (no claim made)" >&2; exit 2
fi
status=$(git status --porcelain)
[ -z "$status" ] || { echo 'claim from a clean checkout' >&2; exit 2; }
git fetch --quiet origin refs/heads/main:refs/remotes/origin/main
base=$(git rev-parse --verify refs/remotes/origin/main^{commit})
tool="$(mktemp)"; trap 'rm -f "$tool"' EXIT
git show "$base:scripts/slice_ledger.py" > "$tool"
python3 -B "$tool" claim "$SET_ID" --agent "$AGENT" ${OPERATOR:+--operator "$OPERATOR"}
# The ledger refreshes origin before claiming. Start at that main, never a local branch.
git switch -c "$branch" --no-track refs/remotes/origin/main || {
  echo 'Claim recorded. Keep this checkout and handle; inspect status before working or releasing.' >&2
  exit 1
}
