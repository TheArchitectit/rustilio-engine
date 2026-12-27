#!/usr/bin/env bash
# claim-set.sh — claim an openspec work set and create its work branch.
#
# Usage: scripts/claim-set.sh <SET-ID> --agent <id> [--operator <login>]
#                            [--base <ref>] [--slug <branch-slug>]
#
# Creates openspec/claims/<SET-ID>.<claim-id>.json, updates sets.md so the
# claim commit passes openspec-sync immediately, and creates work/<slug> from
# <base>. Checks both local claims and remote origin/work/* branches before
# claiming. Commit and push the claim record + sets.md first.
set -euo pipefail

SET_ID=""
AGENT=""
OPERATOR=""
BASE="research/alternate-driver-support"
SLUG=""

usage() {
  sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
  case "$1" in
    --agent)    AGENT="$2"; shift 2 ;;
    --operator) OPERATOR="$2"; shift 2 ;;
    --base)     BASE="$2"; shift 2 ;;
    --slug)     SLUG="$2"; shift 2 ;;
    -h|--help)  usage; exit 0 ;;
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

[ -n "$SLUG" ] || SLUG="$(printf '%s' "$SET_ID" | tr '[:upper:]' '[:lower:]' | tr -d '.')"
BRANCH="work/${SLUG}"
CLAIM_ID="claim-$(date -u +%Y%m%dT%H%M%SZ)"
CLAIMS="openspec/claims"
CLAIM="$CLAIMS/${SET_ID}.${CLAIM_ID}.json"

# Validate set existence, state eligibility, and absence of any active local or
# remote origin/work/* claim before switching branches or writing files.
python3 - "$ROOT" "$SETS" "$CLAIMS" "$SET_ID" <<'PY'
import json, subprocess, sys
from pathlib import Path

root, sets_rel, claims_rel, set_id = sys.argv[1:]
root_p = Path(root)
sets_p = root_p / sets_rel
claims_p = root_p / claims_rel

row_state = None
for line in sets_p.read_text(encoding="utf-8").splitlines():
    if not line.startswith("| ") or line.startswith("| Set "):
        continue
    cells = [c.strip() for c in line.strip().strip("|").split("|")]
    if len(cells) >= 8 and cells[0] == set_id:
        row_state = cells[7].split(",", 1)[0].strip()
        break

if row_state is None:
    print(f"claim-set: no set {set_id} in {sets_rel}", file=sys.stderr)
    raise SystemExit(2)
if row_state not in {"proposed", "abandoned"}:
    print(f"claim-set: {set_id} is already {row_state!r} in {sets_rel}", file=sys.stderr)
    raise SystemExit(2)

def check_record(source: str, raw: str) -> None:
    try:
        rec = json.loads(raw)
    except ValueError:
        return
    if not isinstance(rec, dict):
        return
    if rec.get("set") == set_id and rec.get("status") != "abandoned":
        print(
            f"claim-set: {set_id} is already {rec.get('status')} in {source}",
            file=sys.stderr,
        )
        raise SystemExit(2)

if claims_p.is_dir():
    for f in sorted(claims_p.glob("*.json")):
        if f.name.startswith("TEMPLATE"):
            continue
        check_record(str(f.relative_to(root_p)), f.read_text(encoding="utf-8", errors="replace"))

refs = subprocess.run(
    ["git", "-C", root, "for-each-ref", "--format=%(refname:short)", "refs/remotes/origin/work/"],
    capture_output=True, text=True, check=False,
)
if refs.returncode == 0:
    for ref in [r.strip() for r in refs.stdout.splitlines() if r.strip()]:
        ls = subprocess.run(
            ["git", "-C", root, "ls-tree", "-r", "--name-only", ref, claims_rel],
            capture_output=True, text=True, check=False,
        )
        if ls.returncode != 0:
            continue
        for rel in [p.strip() for p in ls.stdout.splitlines() if p.strip().endswith(".json")]:
            if Path(rel).name.startswith("TEMPLATE"):
                continue
            show = subprocess.run(
                ["git", "-C", root, "show", f"{ref}:{rel}"],
                capture_output=True, text=True, check=False,
            )
            if show.returncode == 0:
                check_record(f"{ref}:{rel}", show.stdout)
PY

if git show-ref --verify --quiet "refs/heads/$BRANCH"; then
  git switch "$BRANCH"
else
  git switch -c "$BRANCH" "$BASE"
fi

mkdir -p "$CLAIMS"
python3 - "$CLAIM" "$SETS" "$SET_ID" "$CLAIM_ID" "$AGENT" "$OPERATOR" "$BRANCH" "$BASE" <<'PY'
import datetime, json, sys
from pathlib import Path

claim_path, sets_path, set_id, claim_id, agent, operator, branch, base = sys.argv[1:]
now = datetime.datetime.now(datetime.timezone.utc)
started_at = now.strftime("%Y-%m-%dT%H:%M:%SZ")
today = now.strftime("%Y-%m-%d")

record = {
    "set": set_id,
    "claim_id": claim_id,
    "agent": agent,
    "operator": operator or None,
    "branch": branch,
    "base": base,
    "started_at": started_at,
    "status": "claimed",
    "blocker": None,
    "reviewer": None,
    "reviewer_note": None,
    "evidence": [],
    "notes": "",
}
with open(claim_path, "w", encoding="utf-8") as fh:
    json.dump(record, fh, indent=2)
    fh.write("\n")

sets_p = Path(sets_path)
lines = sets_p.read_text(encoding="utf-8").splitlines()
updated = []
for line in lines:
    if line.startswith("| ") and not line.startswith("| Set "):
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) >= 9 and cells[0] == set_id:
            cells[7] = "claimed"
            cells[8] = f"{agent}, {branch}, {today}"
            line = "| " + " | ".join(cells) + " |"
    updated.append(line)
sets_p.write_text("\n".join(updated) + "\n", encoding="utf-8")
PY

echo "claimed $SET_ID"
echo "  claim:  $CLAIM"
echo "  sets:   $SETS (updated to claimed)"
echo "  branch: $BRANCH (from $BASE)"
echo "next: commit and push $CLAIM and $SETS first, then follow the set brief."
