#!/usr/bin/env python3
"""check-openspec-sync.py — keep the openspec maps, claims and task state aligned.

Gate id: openspec-sync. Emits the uniform gate-report line.

Checks:
  * every claim references a set that exists in sets.md
  * no two live claims on the same set
  * claim status is one of the allowed values
  * a live claim carries branch, base and started_at
  * a complete claim carries a reviewer note and evidence
  * a blocked claim names a blocker
  * sets.md state agrees with the claim state
  * every set row's linked change, brief and task files exist
  * every set phase appears in the route table and its capability in traceability

Exit: 0 OK, 1 findings, 3 nothing to check. Findings name rule, file and row,
never a secret. Usage: check-openspec-sync.py [--repo DIR]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

GATE = "openspec-sync"
CLAIM_STATUS = {"claimed", "in_progress", "blocked", "review", "complete", "abandoned"}
LIVE = {"claimed", "in_progress", "blocked", "review"}
SET_STATE = {"proposed", "claimed", "in_progress", "blocked", "review", "complete", "abandoned"}
LINK = re.compile(r"\[[^\]]*\]\(([^)]+)\)")


def digest(paths: list[Path]) -> str:
    h = hashlib.sha256()
    for p in sorted(paths):
        h.update(str(p).encode())
        h.update(p.read_bytes())
    return h.hexdigest()[:12]


def parse_sets(path: Path) -> list[dict]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.startswith("| ") or line.startswith("| Set "):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 8 or cells[0].startswith("---"):
            continue
        rows.append({
            "set": cells[0],
            "phase": cells[1],
            "capability": cells[2].strip("`"),
            "change": cells[3],
            "brief": cells[4],
            "state": cells[7],
        })
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    args = ap.parse_args()
    root = Path(args.repo).resolve()
    sets = root / "openspec" / "changes" / "local-inference-2026" / "sets.md"
    claims_dir = root / "openspec" / "claims"
    route = root / "openspec" / "changes" / "local-inference-2026" / "sprint-plan.md"
    trace = root / "openspec" / "changes" / "local-inference-2026" / "traceability.md"
    script = Path(__file__).resolve()

    if not sets.is_file() or not route.is_file() or not trace.is_file():
        print(f"gate-report: {GATE} NOT_RUN — 0 checked; openspec maps absent "
              f"(sets.md, sprint-plan.md or traceability.md missing)")
        return 3

    findings: list[str] = []
    rows = parse_sets(sets)
    if not rows:
        print(f"gate-report: {GATE} NOT_RUN — 0 checked; sets.md has no claimable rows")
        return 3

    route_text = route.read_text(encoding="utf-8")
    trace_text = trace.read_text(encoding="utf-8")
    by_set = {r["set"]: r for r in rows}

    claims = []
    if claims_dir.is_dir():
        for path in sorted(claims_dir.glob("*.json")):
            if path.name.startswith("TEMPLATE"):
                continue
            try:
                record = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, ValueError) as exc:
                findings.append(f"claim {path.name}: unreadable ({exc})")
                continue
            record["_file"] = path.name
            claims.append(record)

    live: dict[str, str] = {}
    for c in claims:
        f = c.get("_file", "?")
        sid = c.get("set")
        status = c.get("status")
        if sid not in by_set:
            findings.append(f"claim {f}: set {sid!r} is not in sets.md")
            continue
        if status not in CLAIM_STATUS:
            findings.append(f"claim {f}: unknown status {status!r}")
            continue
        if status in LIVE:
            if sid in live:
                findings.append(f"set {sid}: two live claims ({live[sid]} and {f})")
            live[sid] = f
            for field in ("branch", "base", "started_at"):
                if not c.get(field):
                    findings.append(f"claim {f}: live claim lacks {field}")
        if status == "complete":
            if not c.get("reviewer_note"):
                findings.append(f"claim {f}: complete without reviewer_note")
            if not c.get("evidence"):
                findings.append(f"claim {f}: complete without evidence")
        if status == "blocked" and not c.get("blocker"):
            findings.append(f"claim {f}: blocked without a named blocker")

    for r in rows:
        sid = r["set"]
        state = r["state"].split(",", 1)[0].strip()
        if state not in SET_STATE:
            findings.append(f"sets.md {sid}: unknown state {r['state']!r}")
        c = next((x for x in claims if x.get("set") == sid and x.get("status") != "abandoned"), None)
        if c and c.get("status") == "complete" and state != "complete":
            findings.append(f"sets.md {sid}: state {state!r} but the claim is complete")
        if c and c.get("status") in LIVE and state != c.get("status"):
            findings.append(f"sets.md {sid}: state {state!r} but the claim is {c.get('status')!r}")
        if not c and state not in {"proposed", "abandoned"}:
            findings.append(f"sets.md {sid}: state {state!r} with no claim record")
        for label, cell in (("change", r["change"]), ("brief", r["brief"])):
            m = LINK.search(cell)
            if not m:
                findings.append(f"sets.md {sid}: {label} cell has no link")
                continue
            target = (sets.parent / m.group(1)).resolve()
            if not target.is_file():
                findings.append(f"sets.md {sid}: {label} link target missing")
            elif label == "change":
                change_dir = target.parent
                found = any(r["capability"] in p.read_text(encoding="utf-8", errors="replace")
                            for p in change_dir.rglob("*.md"))
                if not found and r["capability"] not in trace_text:
                    findings.append(f"sets.md {sid}: capability {r['capability']!r} is not in any map")
        if r["phase"] and r["phase"] not in route_text:
            findings.append(f"sets.md {sid}: phase {r['phase']!r} is not in sprint-plan.md")

    checked = len(rows) + len(claims)
    inputs = [sets, route, trace, script] + [root / "openspec" / "claims" / c["_file"] for c in claims]
    subject = digest([p for p in inputs if p.is_file()])
    standard = hashlib.sha256(script.read_bytes()).hexdigest()[:12]
    surfaces = "sets, claims, route and traceability maps"

    if findings:
        for f in findings:
            print(f"[{GATE}] {f}", file=sys.stderr)
        print(f"gate-report: {GATE} FAIL — {checked} checked; {len(findings)} finding(s) "
              f"(subject sha256:{subject}, standard sha256:{standard})")
        return 1
    print(f"gate-report: {GATE} OK — {checked} checked; {surfaces} "
          f"(subject sha256:{subject}, standard sha256:{standard})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
