#!/usr/bin/env python3
"""Render every openspec work-set claim as one status table.

Usage: scripts/claims-status.py [--repo DIR] [--local-only] [--json]

Reads openspec/claims/*.json locally and, unless --local-only is set, also
inspects remote origin/work/* branches so concurrent agents can see unmerged
claims before colliding. The template file is ignored.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

STATUSES = ("claimed", "in_progress", "blocked", "review", "complete", "abandoned")
STATUS_RANK = {
    "abandoned": 0,
    "claimed": 1,
    "in_progress": 2,
    "blocked": 2,
    "review": 3,
    "complete": 4,
}


def parse_claim(raw: str, name: str, source: str) -> dict:
    try:
        record = json.loads(raw)
    except ValueError as exc:
        return {"set": name, "status": "INVALID", "notes": str(exc), "_file": name, "source": source}
    if not isinstance(record, dict):
        return {
            "set": name,
            "status": "INVALID",
            "notes": "expected a JSON object",
            "_file": name,
            "source": source,
        }
    record["_file"] = name
    record["source"] = source
    return record


def load_local(root: Path) -> list[dict]:
    claims_dir = root / "openspec" / "claims"
    rows: list[dict] = []
    if not claims_dir.is_dir():
        return rows
    for path in sorted(claims_dir.glob("*.json")):
        if path.name.startswith("TEMPLATE"):
            continue
        try:
            raw = path.read_text(encoding="utf-8")
        except OSError as exc:
            rows.append({"set": path.name, "status": "INVALID", "notes": str(exc), "_file": path.name, "source": "local"})
            continue
        rows.append(parse_claim(raw, path.name, "local"))
    return rows


def load_remote_work_claims(root: Path) -> list[dict]:
    refs = subprocess.run(
        ["git", "-C", str(root), "for-each-ref", "--format=%(refname:short)", "refs/remotes/origin/work/"],
        capture_output=True,
        text=True,
        check=False,
    )
    if refs.returncode != 0:
        return []
    rows: list[dict] = []
    for ref in [r.strip() for r in refs.stdout.splitlines() if r.strip()]:
        ls = subprocess.run(
            ["git", "-C", str(root), "ls-tree", "-r", "--name-only", ref, "openspec/claims"],
            capture_output=True,
            text=True,
            check=False,
        )
        if ls.returncode != 0:
            continue
        for rel in [p.strip() for p in ls.stdout.splitlines() if p.strip().endswith(".json")]:
            name = Path(rel).name
            if name.startswith("TEMPLATE"):
                continue
            show = subprocess.run(
                ["git", "-C", str(root), "show", f"{ref}:{rel}"],
                capture_output=True,
                text=True,
                check=False,
            )
            if show.returncode == 0:
                rows.append(parse_claim(show.stdout, name, f"remote ({ref})"))
    return rows


def load(root: Path, include_remote: bool = True) -> list[dict]:
    by_file: dict[str, dict] = {}
    for rec in load_local(root):
        by_file[rec["_file"]] = rec
    if include_remote:
        for rec in load_remote_work_claims(root):
            fname = rec["_file"]
            if fname not in by_file:
                by_file[fname] = rec
            else:
                cur_rank = STATUS_RANK.get(str(by_file[fname].get("status")), -1)
                new_rank = STATUS_RANK.get(str(rec.get("status")), -1)
                if new_rank > cur_rank:
                    by_file[fname] = rec
    return list(by_file.values())


def set_states(root: Path) -> dict[str, str]:
    sets_path = root / "openspec" / "changes" / "local-inference-2026" / "sets.md"
    states: dict[str, str] = {}
    if not sets_path.is_file():
        return states
    for line in sets_path.read_text(encoding="utf-8").splitlines():
        if not line.startswith("| ") or line.startswith("| Set "):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) >= 8:
            states[cells[0]] = cells[7]
    return states


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=str(Path(__file__).resolve().parent.parent))
    ap.add_argument("--local-only", action="store_true")
    ap.add_argument("--json", action="store_true", dest="as_json")
    args = ap.parse_args(argv)
    root = Path(args.repo).resolve()

    rows = load(root, include_remote=not args.local_only)
    states = set_states(root)
    if args.as_json:
        json.dump(rows, sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0
    if not rows:
        print("no claims in openspec/claims/")
        return 0
    print("| Set | Status | Agent | Branch | Started | Blocker | sets.md state | Source |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for r in sorted(rows, key=lambda x: (str(x.get("set", "")), str(x.get("_file", "")))):
        print(
            "| {set} | {status} | {agent} | {branch} | {started} | {blocker} | {state} | {source} |".format(
                set=r.get("set", "?"),
                status=r.get("status", "?"),
                agent=r.get("agent") or "—",
                branch=r.get("branch") or "—",
                started=r.get("started_at") or "—",
                blocker=r.get("blocker") or "—",
                state=states.get(str(r.get("set", "")), "—"),
                source=r.get("source") or "local",
            )
        )
    bad = [r for r in rows if r.get("status") not in STATUSES]
    if bad:
        print(f"\n{len(bad)} claim(s) have an unknown status", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
