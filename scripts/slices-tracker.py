#!/usr/bin/env python3
"""slices-tracker.py: generate the per-slice tracking view (single generator).

Every cell is derived fresh from live inputs, never hand-edited:

  * openspec/slices/registry.jsonl       ids, aliases, change package,
                                         depends_on, dep_notes, blocked_on
  * <board-ref>:BOARD.md                 claim state, holder and age; default
                                         refs/claims/ledger (read with `git show`)
  * openspec/slices/requirement-map.md   requirement id -> owning slice
  * openspec/slices/slice-scope.md       slice -> package + owned task ids
  * openspec/changes/<package>/tasks.md  task checkboxes

It prints the tracking table plus the parallel view. "Claimable now" is exactly
the slice_ledger tool's `next` semantics: a slice is ready when its ledger state
is `proposed`, every `depends_on` is `accepted`, and no `blocked_on` entry is
open. Nothing is invented: when the board ref is absent the state falls back to
the registry entry's declared `baseline.state` and the header says so.

Read-only. No network beyond the configured git object store. Redirect stdout to
openspec/slices/tracking.md.

Exit: 0 ok | 2 usage/config | 3 required input missing.
"""
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
REGISTRY = REPO / "openspec/slices/registry.jsonl"
REQUIREMENTS = REPO / "openspec/slices/requirement-map.md"
SCOPE = REPO / "openspec/slices/slice-scope.md"
BOARD_REF = "refs/claims/ledger"

REBUILD_NOTE = (
    "2026-12-27: the registry dependency edges were re-derived to true consumed-"
    "artifact edges at the owner's direction. SL-0009 (P3.1a), SL-0011 (P3.2a) and "
    "SL-0015 (P5.1a) no longer carry the blanket all-P0 edge; see `dep_notes` in "
    "`registry.jsonl` and the plan revision note in the umbrella `sprint-plan.md`."
    " GPU-only release readiness (SL-0018) also requires the measured P5.2"
    " device path (SL-0017); CPU fixtures cannot satisfy this dependency."
)

REQ_ROW = re.compile(r"^\|\s*([a-z0-9]+(?:-[a-z0-9]+)*-\d+)\s*\|\s*[^|]*\|\s*(SL-\d{4})\s*\|")
SCOPE_HEAD = re.compile(r"^##\s+(SL-\d{4})\b.*package:\s*([A-Za-z0-9_-]+)")
SCOPE_TASKS = re.compile(r"^-\s+\*\*Owned tasks:\*\*\s*(.+)$")
BOARD_ROW = re.compile(r"^\|\s*(SL-\d{4})\s*\|")


def die(code, msg):
    print("slices-tracker: %s" % msg, file=sys.stderr)
    return code


def load_registry(path):
    reg, order = {}, []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        r = json.loads(line)
        if r["id"] in reg:
            raise ValueError("duplicate slice id %s" % r["id"])
        reg[r["id"]] = r
        order.append(r["id"])
    return reg, order


def package_total(reg, req_map):
    """Requirement ids per change package, counted from the requirement map."""
    totals = {}
    for r in reg.values():
        totals.setdefault(r["change"], 0)
    for sid, ids in req_map.items():
        pkg = reg[sid]["change"]
        totals[pkg] = totals.get(pkg, 0) + len(ids)
    return totals


def load_requirements(path):
    req_map = {}
    seen = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        m = REQ_ROW.match(line)
        if not m:
            continue
        rid, sid = m.group(1), m.group(2)
        if rid in seen:
            raise ValueError("requirement %s assigned twice (%s, %s)" % (rid, seen[rid], sid))
        seen[rid] = sid
        req_map.setdefault(sid, []).append(rid)
    return req_map


def load_scope(path):
    scope, current = {}, None
    for line in path.read_text(encoding="utf-8").splitlines():
        h = SCOPE_HEAD.match(line)
        if h:
            current = h.group(1)
            scope[current] = {"package": h.group(2), "tasks": []}
            continue
        if current:
            t = SCOPE_TASKS.match(line)
            if t:
                scope[current]["tasks"] = [x.strip() for x in t.group(1).split(",") if x.strip()]
            elif line.startswith("## "):
                current = None
    return scope


def board_states(repo, ref):
    """Return {id: {state, holder, since}} parsed from <ref>:BOARD.md, or None."""
    try:
        p = subprocess.run(["git", "-C", str(repo), "show", "%s:BOARD.md" % ref],
                           capture_output=True, text=True)
    except OSError:
        return None
    if p.returncode:
        return None
    out = {}
    for line in p.stdout.splitlines():
        if not BOARD_ROW.match(line):
            continue
        cols = [c.strip() for c in line.split("|")]
        if len(cols) < 7:
            continue
        out[cols[1]] = {"state": cols[3] or "proposed",
                        "holder": cols[4], "since": cols[6]}
    return out or None


def baseline_states(reg):
    return {sid: {"state": (r.get("baseline") or {}).get("state", "proposed"),
                  "holder": "", "since": ""} for sid, r in reg.items()}


def task_counts(repo, package, ids):
    path = repo / "openspec/changes" / package / "tasks.md"
    text = path.read_text(encoding="utf-8") if path.is_file() else ""
    ticked = open_ = missing = 0
    for tid in ids:
        pat = re.compile(r"^[ \t]*-\s*\[([ xX])\]\s+" + re.escape(tid) + r"(?![0-9A-Za-z.])",
                         re.M)
        m = pat.search(text)
        if not m:
            missing += 1
        elif m.group(1).lower() == "x":
            ticked += 1
        else:
            open_ += 1
    return ticked, open_, missing


def unmet(reg, states, sid):
    r = reg[sid]
    return ([d for d in r.get("depends_on", []) if states[d]["state"] != "accepted"]
            + list(r.get("blocked_on", [])))


def ready(reg, order, states):
    return [sid for sid in order
            if states[sid]["state"] == "proposed" and not unmet(reg, states, sid)]


def lane_projection(reg, order):
    """Batch the registry DAG by depends_on only (ignore live state and blocked_on).

    This is a dependency projection, not a claim state: it answers "which slices
    could be claimed together if every earlier dependency were accepted", so the
    parallel shape is visible even while a transient live claim holds a slice.
    Open decisions are annotated separately, never silently dropped.
    """
    accepted, batches = set(), []
    while True:
        batch = [sid for sid in order if sid not in accepted
                 and all(d in accepted for d in reg[sid].get("depends_on", []))]
        if not batch:
            break
        batches.append(batch)
        accepted |= set(batch)
    return batches


def label(reg, sid):
    return "%s(%s)" % (sid, reg[sid].get("alias", ""))


def blockers_text(reg, states, sid):
    waiting = unmet(reg, states, sid)
    return ", ".join(waiting) if waiting else "—"


def next_text(reg, states, sid):
    st = states[sid]["state"]
    if st == "accepted":
        return "accepted — no action; evidence stands"
    if st == "in_review":
        return "in review — independent accept or reject"
    if st == "claimed":
        return "held by %s — heartbeat, submit or release" % (states[sid]["holder"] or "a holder")
    if st == "blocked":
        return "blocked — unblock when its named blocker clears"
    waiting = unmet(reg, states, sid)
    if not waiting:
        return "parent ready — check `python3 -B scripts/collaboration.py next` for PT availability"
    return "waiting on " + ", ".join(waiting)


def render(reg, order, states, req_map, scope, totals, source_note):
    lines = []
    lines.append("# Slice tracking")
    lines.append("")
    lines.append("**Generated by `scripts/slices-tracker.py` — do not edit.** Every row is")
    lines.append("derived from the registry, the shared ledger's `BOARD.md`, the")
    lines.append("requirement map and the task boxes; regenerate instead of editing.")
    lines.append("")
    lines.append("**Rebuild note.** " + REBUILD_NOTE)
    lines.append("")
    lines.append("**Claim state source.** " + source_note)
    lines.append("")
    lines.append("Columns: *requirements* is `bound/total` — bound = requirement ids")
    lines.append("this slice owns in `requirement-map.md`; total = requirement ids in its")
    lines.append("change package. *tasks* is `ticked/open` over the slice's owned task rows.")
    lines.append("*blockers* are true dependency edges not yet accepted plus any open")
    lines.append("decision (`blocked_on`).")
    lines.append("")
    lines.append("| Slice | Alias | State | Holder | Requirements | Tasks | Blockers | NEXT |")
    lines.append("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for sid in order:
        r = reg[sid]
        st = states[sid]
        bound = len(req_map.get(sid, []))
        total = totals.get(r["change"], 0)
        ticked, open_, missing = task_counts(REPO, r["change"], scope.get(sid, {}).get("tasks", []))
        task_cell = "%d/%d" % (ticked, open_)
        if missing:
            task_cell += " (%d unmapped)" % missing
        lines.append("| %s | %s | %s | %s | %d/%d | %s | %s | %s |" % (
            sid, r.get("alias", ""), st["state"], st["holder"] or "—", bound, total,
            task_cell, blockers_text(reg, states, sid), next_text(reg, states, sid)))
    lines.append("")

    ready_ids = ready(reg, order, states)
    lines.append("## Parallel view — parent dependencies clear")
    lines.append("")
    if ready_ids:
        lines.append("%d parent slice(s) have no unmet parent dependencies: **%s**." % (
            len(ready_ids), ", ".join(label(reg, s) for s in ready_ids)))
        lines.append("")
        lines.append("This snapshot does not include partition claims. Consult the live ledger before checkout:")
        lines.append("")
        for sid in ready_ids:
            lines.append("- **%s** — %s" % (label(reg, sid), next_text(reg, states, sid)))
    else:
        lines.append("Nothing is claimable now: every proposed slice still waits on a true")
        lines.append("dependency or an open decision. This is an honest blocked state, not an")
        lines.append("invitation to loosen an edge.")
    lines.append("")

    blocked = [(sid, unmet(reg, states, sid)) for sid in order
               if states[sid]["state"] == "proposed" and unmet(reg, states, sid)]
    lines.append("## Blocked and on what")
    lines.append("")
    if blocked:
        for sid, waiting in blocked:
            detail = []
            for d in waiting:
                if d in reg:
                    note = (reg[sid].get("dep_notes") or {}).get(d)
                    detail.append("%s%s" % (label(reg, d), " — " + note if note else ""))
                else:
                    detail.append("%s (open decision)" % d)
            lines.append("- **%s** waits on %s" % (label(reg, sid), "; ".join(detail)))
    else:
        lines.append("No proposed slice is blocked.")
    lines.append("")

    lines.append("## Dependency lane projection (registry-only, not a claim state)")
    lines.append("")
    lines.append("If every earlier dependency were accepted, the batches below could be")
    lines.append("claimed in parallel. It is derived from `depends_on` alone, so it shows the")
    lines.append("available width even while a live claim holds a slice; an item marked")
    lines.append("*also gated* still needs its open decision first.")
    lines.append("")
    for i, batch in enumerate(lane_projection(reg, order)):
        shown = []
        for sid in batch:
            decided = reg[sid].get("blocked_on", [])
            shown.append(label(reg, sid) + (" *also gated: %s*" % ", ".join(decided) if decided else ""))
        lines.append("- **Batch %d** — %s" % (i, ", ".join(shown)))
    lines.append("")
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--repo", default=str(REPO))
    ap.add_argument("--registry", default=str(REGISTRY))
    ap.add_argument("--requirements", default=str(REQUIREMENTS))
    ap.add_argument("--scope", default=str(SCOPE))
    ap.add_argument("--board-ref", default=BOARD_REF)
    ap.add_argument("--builtin-baseline", action="store_true",
                    help="ignore the ledger board and use the registry baseline states")
    a = ap.parse_args(argv)
    repo = Path(a.repo)

    try:
        reg, order = load_registry(Path(a.registry))
        req_map = load_requirements(Path(a.requirements))
        scope = load_scope(Path(a.scope))
    except (OSError, ValueError, KeyError, json.JSONDecodeError) as exc:
        return die(3, "cannot read planning inputs: %s" % exc)

    unknown = sorted(set(req_map) - set(reg))
    if unknown:
        return die(3, "requirement map names unknown slices: %s" % ", ".join(unknown))

    totals = package_total(reg, req_map)

    states = None
    if not a.builtin_baseline:
        states = board_states(repo, a.board_ref)
    if states:
        source = ("live ledger `%s:BOARD.md`; missing rows fall back to the registry "
                  "baseline state." % a.board_ref)
        for sid in order:
            states.setdefault(sid, {"state": (reg[sid].get("baseline") or {}).get("state", "proposed"),
                                    "holder": "", "since": ""})
    else:
        states = baseline_states(reg)
        source = ("registry `baseline.state` (ledger board `%s` unavailable in this "
                  "checkout; states are the declared baseline, not a live claim)." % a.board_ref)

    print(render(reg, order, states, req_map, scope, totals, source), end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
