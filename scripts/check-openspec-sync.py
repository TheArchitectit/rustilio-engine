#!/usr/bin/env python3
"""check-openspec-sync.py — keep the openspec maps, claims and task state aligned.

Gate id: openspec-sync. Emits the uniform gate-report line.

Checks:
  * every claim is a valid JSON object referencing a set that exists in sets.md
  * no two non-abandoned claims on the same set (live+live, complete+live, complete+complete)
  * claim status is one of the allowed values
  * a live claim carries non-empty branch, base and started_at
  * a complete claim carries in-repo existing reviewer_note and evidence files
  * a blocked claim names a non-empty blocker
  * sets.md state agrees with the claim state
  * every set row's linked change, brief and change tasks.md exist inside the repo
  * a complete set has no unchecked task boxes in its tasks.md section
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
TASK_UNCHECKED = re.compile(r"^\s*-\s+\[\s\]\s+")
TASK_CHECKED = re.compile(r"^\s*-\s+\[[xX]\]\s+")
HEADING_H2 = re.compile(r"^##\s+(.+?)\s*$")


def digest(root: Path, paths: list[Path]) -> str:
    """Hash repo-relative paths and bytes so the subject digest is clone-path independent."""
    h = hashlib.sha256()
    keyed: list[tuple[str, Path]] = []
    for p in paths:
        rp = p.resolve()
        try:
            label = rp.relative_to(root).as_posix()
        except ValueError:
            label = rp.name
        keyed.append((label, rp))
    for label, rp in sorted(keyed, key=lambda item: item[0]):
        h.update(label.encode("utf-8"))
        h.update(b"\0")
        h.update(rp.read_bytes())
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


def resolve_in_repo(root: Path, base_dir: Path, raw_ref: str) -> Path | None:
    """Resolve a markdown or repo-relative file path, rejecting traversal outside root."""
    cleaned = raw_ref.split("#", 1)[0].strip()
    if not cleaned:
        return None
    candidate = (base_dir / cleaned).resolve()
    if not candidate.is_relative_to(root):
        return None
    if not candidate.is_file():
        return None
    return candidate


def non_empty_str(value: object) -> bool:
    return isinstance(value, str) and bool(value.strip())


def check_complete_tasks(tasks_path: Path, set_id: str) -> str | None:
    """Verify a complete set has checked tasks and no unchecked boxes in tasks.md."""
    lines = tasks_path.read_text(encoding="utf-8", errors="replace").splitlines()
    section_re = re.compile(rf"^{re.escape(set_id)}(?:\s|$|[—–:-])")
    in_section = False
    found_section = False
    section_lines: list[str] = []
    for line in lines:
        m = HEADING_H2.match(line)
        if m:
            if in_section:
                break
            if section_re.match(m.group(1)):
                in_section = True
                found_section = True
                continue
        elif in_section:
            section_lines.append(line)

    scope = section_lines if found_section else lines
    unchecked = sum(1 for ln in scope if TASK_UNCHECKED.match(ln))
    checked = sum(1 for ln in scope if TASK_CHECKED.match(ln))
    if unchecked > 0:
        return f"tasks.md has {unchecked} unchecked task(s) for complete set {set_id}"
    if checked == 0:
        return f"tasks.md has no checked task(s) for complete set {set_id}"
    return None


def check_repo(root: Path, script: Path | None = None) -> tuple[int, list[str], str]:
    root = root.resolve()
    script_path = (script or Path(__file__)).resolve()
    sets = root / "openspec" / "changes" / "local-inference-2026" / "sets.md"
    claims_dir = root / "openspec" / "claims"
    route = root / "openspec" / "changes" / "local-inference-2026" / "sprint-plan.md"
    trace = root / "openspec" / "changes" / "local-inference-2026" / "traceability.md"

    if not sets.is_file() or not route.is_file() or not trace.is_file():
        report = (
            f"gate-report: {GATE} NOT_RUN — 0 checked; openspec maps absent "
            f"(sets.md, sprint-plan.md or traceability.md missing)"
        )
        return 3, [], report

    rows = parse_sets(sets)
    if not rows:
        report = f"gate-report: {GATE} NOT_RUN — 0 checked; sets.md has no claimable rows"
        return 3, [], report

    findings: list[str] = []
    route_text = route.read_text(encoding="utf-8")
    trace_text = trace.read_text(encoding="utf-8")
    by_set = {r["set"]: r for r in rows}

    claims: list[dict] = []
    claim_files: list[Path] = []
    if claims_dir.is_dir():
        for path in sorted(claims_dir.glob("*.json")):
            if path.name.startswith("TEMPLATE"):
                continue
            claim_files.append(path)
            try:
                record = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, ValueError) as exc:
                findings.append(f"claim {path.name}: unreadable ({exc})")
                continue
            if not isinstance(record, dict):
                findings.append(f"claim {path.name}: expected a JSON object")
                continue
            record["_file"] = path.name
            claims.append(record)

    live: dict[str, str] = {}
    active_by_set: dict[str, list[dict]] = {}
    for c in claims:
        f = c.get("_file", "?")
        sid = c.get("set")
        status = c.get("status")
        if not isinstance(sid, str) or sid not in by_set:
            findings.append(f"claim {f}: set {sid!r} is not in sets.md")
            continue
        if not isinstance(status, str) or status not in CLAIM_STATUS:
            findings.append(f"claim {f}: unknown status {status!r}")
            continue
        if status != "abandoned":
            active_by_set.setdefault(sid, []).append(c)
        if status in LIVE:
            if sid in live:
                findings.append(f"set {sid}: two live claims ({live[sid]} and {f})")
            live[sid] = f
            for field in ("branch", "base", "started_at"):
                if not non_empty_str(c.get(field)):
                    findings.append(f"claim {f}: live claim lacks {field}")
        if status == "complete":
            note = c.get("reviewer_note")
            if not non_empty_str(note):
                findings.append(f"claim {f}: complete without reviewer_note")
            elif resolve_in_repo(root, root, note) is None:
                findings.append(f"claim {f}: reviewer_note target missing or outside repo ({note!r})")
            ev = c.get("evidence")
            if not isinstance(ev, list) or not ev:
                findings.append(f"claim {f}: complete without evidence")
            else:
                for item in ev:
                    if not non_empty_str(item):
                        findings.append(f"claim {f}: empty or non-string evidence entry")
                    elif resolve_in_repo(root, root, item) is None:
                        findings.append(f"claim {f}: evidence target missing or outside repo ({item!r})")
        if status == "blocked":
            blocker = c.get("blocker")
            valid_blocker = non_empty_str(blocker) or (isinstance(blocker, dict) and bool(blocker))
            if not valid_blocker:
                findings.append(f"claim {f}: blocked without a named blocker")

    for sid, active in sorted(active_by_set.items()):
        if len(active) > 1 and not all(c.get("status") in LIVE for c in active):
            names = ", ".join(c["_file"] for c in active)
            findings.append(f"set {sid}: multiple active claims ({names})")

    for r in rows:
        sid = r["set"]
        state = r["state"].split(",", 1)[0].strip()
        if state not in SET_STATE:
            findings.append(f"sets.md {sid}: unknown state {r['state']!r}")
        active = active_by_set.get(sid, [])
        c = active[0] if len(active) == 1 else None
        if c and c.get("status") == "complete" and state != "complete":
            findings.append(f"sets.md {sid}: state {state!r} but the claim is complete")
        if c and c.get("status") in LIVE and state != c.get("status"):
            findings.append(f"sets.md {sid}: state {state!r} but the claim is {c.get('status')!r}")
        if not active and state not in {"proposed", "abandoned"}:
            findings.append(f"sets.md {sid}: state {state!r} with no claim record")

        change_dir: Path | None = None
        for label, cell in (("change", r["change"]), ("brief", r["brief"])):
            m = LINK.search(cell)
            if not m:
                findings.append(f"sets.md {sid}: {label} cell has no link")
                continue
            target = resolve_in_repo(root, sets.parent, m.group(1))
            if target is None:
                findings.append(f"sets.md {sid}: {label} link target missing or outside repo")
            elif label == "change":
                change_dir = target.parent
                found = any(
                    r["capability"] in p.read_text(encoding="utf-8", errors="replace")
                    for p in change_dir.rglob("*.md")
                )
                if not found and r["capability"] not in trace_text:
                    findings.append(f"sets.md {sid}: capability {r['capability']!r} is not in any map")

        if change_dir is not None:
            tasks_path = change_dir / "tasks.md"
            if not tasks_path.is_file():
                findings.append(f"sets.md {sid}: change tasks.md missing")
            elif state == "complete" or (c is not None and c.get("status") == "complete"):
                task_err = check_complete_tasks(tasks_path, sid)
                if task_err:
                    findings.append(f"sets.md {sid}: {task_err}")

        if r["phase"] and r["phase"] not in route_text:
            findings.append(f"sets.md {sid}: phase {r['phase']!r} is not in sprint-plan.md")

    checked = len(rows) + len(claim_files)
    inputs = [sets, route, trace, script_path] + claim_files
    subject = digest(root, [p for p in inputs if p.is_file()])
    standard = hashlib.sha256(script_path.read_bytes()).hexdigest()[:12]
    surfaces = "sets, claims, route and traceability maps"

    if findings:
        report = (
            f"gate-report: {GATE} FAIL — {checked} checked; {len(findings)} finding(s) "
            f"(subject sha256:{subject}, standard sha256:{standard})"
        )
        return 1, findings, report

    report = (
        f"gate-report: {GATE} OK — {checked} checked; {surfaces} "
        f"(subject sha256:{subject}, standard sha256:{standard})"
    )
    return 0, [], report


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    args = ap.parse_args(argv)
    rc, findings, report = check_repo(Path(args.repo))
    for f in findings:
        print(f"[{GATE}] {f}", file=sys.stderr)
    print(report)
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
