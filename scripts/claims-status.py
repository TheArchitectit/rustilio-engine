#!/usr/bin/env python3
"""Render every openspec work-set claim as one status table.

Usage: scripts/claims-status.py [--json]

Reads openspec/claims/*.json. The template file is ignored. Several agents can
claim different sets at once; this is the one place that shows all of them.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLAIMS = ROOT / "openspec" / "claims"
SETS = ROOT / "openspec" / "changes" / "local-inference-2026" / "sets.md"
STATUSES = ("claimed", "in_progress", "blocked", "review", "complete", "abandoned")


def load() -> list[dict]:
    rows = []
    for path in sorted(CLAIMS.glob("*.json")):
        if path.name.startswith("TEMPLATE"):
            continue
        try:
            record = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            rows.append({"set": path.name, "status": "INVALID", "notes": str(exc)})
            continue
        record["_file"] = path.name
        rows.append(record)
    return rows


def set_states() -> dict[str, str]:
    states = {}
    if not SETS.is_file():
        return states
    for line in SETS.read_text(encoding="utf-8").splitlines():
        if not line.startswith("| ") or line.startswith("| Set "):
            continue
        cells = [c.strip() for c in line.strip("|").split("|")]
        if len(cells) >= 8:
            states[cells[0]] = cells[7]
    return states


def main() -> int:
    rows = load()
    states = set_states()
    if "--json" in sys.argv:
        json.dump(rows, sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0
    if not rows:
        print("no claims in openspec/claims/")
        return 0
    print("| Set | Status | Agent | Branch | Started | Blocker | sets.md state |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    for r in sorted(rows, key=lambda x: x.get("set", "")):
        print("| {set} | {status} | {agent} | {branch} | {started} | {blocker} | {state} |".format(
            set=r.get("set", "?"),
            status=r.get("status", "?"),
            agent=r.get("agent") or "—",
            branch=r.get("branch") or "—",
            started=r.get("started_at") or "—",
            blocker=r.get("blocker") or "—",
            state=states.get(r.get("set", ""), "—"),
        ))
    bad = [r for r in rows if r.get("status") not in STATUSES]
    if bad:
        print(f"\n{len(bad)} claim(s) have an unknown status", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
