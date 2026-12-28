#!/usr/bin/env python3
"""Offline structural validator for the local-inference-2026 product plan.

Read-only, stdlib-only. Checks required planning files, spec structure (ADDED
Requirements, >=2 named SHALL requirements with >=2 WHEN/THEN scenarios each),
sprint child ids (Pn.Na/b), unchecked proposals or exact reviewed baseline tasks, traceability requirement and child
coverage (no orphans), and resolvable local Markdown links. Missing files are
reported as findings, never exceptions, so a change under concurrent writing
yields a usable diagnostic. The tool never edits any file.
Usage: python3 scripts/check-product-plan.py [CHANGE_DIR ...]
"""
import json
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

REQ = re.compile(r"^###\s+Requirement:\s*(.+?)\s*$", re.M)
SCEN = re.compile(r"^####\s+Scenario:\s*(.+?)\s*$", re.M)
ADDED = re.compile(r"^##\s+ADDED Requirements\s*$", re.M)
CHILD = re.compile(r"^##\s+(P\d\.\d[a-z])\b", re.M)
CHILD_ANY = re.compile(r"P\d\.\d[a-z]")
LINK = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
CHECKED = re.compile(r"^[ \t]*-\s*\[[xX]\]", re.M)
OPEN = re.compile(r"^[ \t]*-\s*\[\s\]", re.M)
HEADING = re.compile(r"^#{1,6}\s+(.*\S)\s*$", re.M)
FENCE = re.compile(r"```.*?```", re.S)
CODE = re.compile(r"`[^`\n]*`")
SHALL = re.compile(r"\bSHALL\b")

REQUIRED = ("proposal.md", "design.md", "tasks.md", "sprint-plan.md", "traceability.md")


@dataclass(frozen=True)
class Finding:
    level: str          # "error" or "warn"
    code: str
    where: str
    detail: str

    def render(self):
        return f"{self.level.upper():5} {self.code:22} {self.where}: {self.detail}"


@dataclass(frozen=True)
class ChangeSpec:
    name: str
    capabilities: tuple
    sprints: tuple
    phase: int | None  # P-number for child ids; None for the umbrella parent


PLAN = {
    "local-inference-2026": ChangeSpec("local-inference-2026", ("release-evidence",),
                                       ("01-portfolio-review",), None),
    "product-evidence": ChangeSpec("product-evidence", ("baseline-ledger", "gate-integrity"),
                                   ("01-baseline-ledger", "02-gate-integrity"), 0),
    "product-core": ChangeSpec("product-core", ("artifact-lifecycle", "graph-state"),
                               ("01-artifact-lifecycle", "02-graph-state"), 1),
    "product-loopback": ChangeSpec("product-loopback", ("text-contract", "request-lifecycle"),
                                   ("01-text-contract", "02-request-lifecycle"), 2),
    "product-measurement": ChangeSpec(
        "product-measurement", ("matched-benchmark", "resource-accounting"),
        ("01-matched-benchmark", "02-resource-accounting"), 3),
    "product-efficiency": ChangeSpec(
        "product-efficiency", ("packed-operators", "residency-policy"),
        ("01-packed-operators", "02-residency-policy"), 4),
    "product-accelerator": ChangeSpec(
        "product-accelerator", ("device-qualification", "accelerated-inference"),
        ("01-device-qualification", "02-accelerated-inference"), 5),
    "product-release": ChangeSpec(
        "product-release", ("release-readiness", "expansion-qualification"),
        ("01-release-readiness", "02-expansion-qualification"), 6),
}


def _read(path):
    try:
        return path.read_text(encoding="utf-8")
    except OSError:
        return None


def _norm(text):
    return re.sub(r"\s+", " ", text.replace("`", "")).strip()


def _slug(text):
    return re.sub(r"[^\w\s-]", "", text.strip().lower()).replace(" ", "-")


def _anchors(path):
    text = _read(path) or ""
    return {_slug(m.group(1)) for m in HEADING.finditer(text)}


def _check_spec(rel, text, add):
    marks = list(REQ.finditer(text))
    names = [m.group(1).strip() for m in marks]
    if len(names) < 2:
        add("error", "FEW_REQUIREMENTS", rel, f"{len(names)} named requirement(s); need >=2")
    for i, m in enumerate(marks):
        end = marks[i + 1].start() if i + 1 < len(marks) else len(text)
        body, name = text[m.end():end], names[i]
        where = f"{rel} :: {name}"
        scens = list(SCEN.finditer(body))
        head = body[:scens[0].start()] if scens else body
        prose = CODE.sub("", FENCE.sub("", head))
        if not SHALL.search(prose):
            add("error", "REQ_NO_SHALL", where,
                "no standalone SHALL in requirement text before scenarios")
        if len(scens) < 2:
            add("error", "REQ_FEW_SCENARIOS", where, f"{len(scens)} scenario(s); need >=2")
        for j, s in enumerate(scens):
            send = scens[j + 1].start() if j + 1 < len(scens) else len(body)
            sb = body[s.end():send]
            if "**WHEN**" not in sb or "**THEN**" not in sb:
                add("error", "SCENARIO_INCOMPLETE", where,
                    f"scenario '{s.group(1).strip()}' lacks WHEN or THEN")
    return names


def _check_links(change_dir, rel, text, add):
    base = Path(change_dir) / Path(rel).parent
    for m in LINK.finditer(text):
        raw = m.group(1).strip()
        if raw.startswith(("#", "mailto:")) or "://" in raw:
            continue
        target_part, _, frag = raw.partition("#")
        if not target_part:
            continue
        target = base / target_part
        if not target.exists():
            add("error", "BROKEN_LINK", rel, f"link target missing: {raw}")
        elif frag and target.suffix == ".md" and frag not in _anchors(target):
            add("error", "BROKEN_ANCHOR", rel, f"anchor not found: {raw}")


def _check_foreign(root, cid, add):
    """Resolve a cross-package child ref against the expected sibling brief."""
    where = "traceability.md"
    m = re.match(r"P(\d)\.(\d)[a-z]$", cid)
    peer = next((s for s in PLAN.values()
                 if s.phase is not None and m and s.phase == int(m.group(1))), None)
    if peer is None or not 1 <= int(m.group(2)) <= len(peer.sprints):
        add("error", "ORPHAN_REF", where, f"references undefined child {cid}")
        return
    brief = peer.sprints[int(m.group(2)) - 1]
    rel = f"{peer.name}/sprints/{brief}.md"
    text = _read(root / peer.name / "sprints" / f"{brief}.md")
    if text is None:
        add("error", "FOREIGN_MISSING", where, f"{cid}: foreign brief {rel} is absent")
        return
    ids = CHILD.findall(text)
    if cid in ids:
        return
    if ids:
        add("error", "FOREIGN_PHASE", where,
            f"{cid}: {rel} declares {', '.join(ids)} instead")
    else:
        add("error", "ORPHAN_REF", where, f"{cid}: no child heading in {rel}")


def reviewed_baselines(change_dir):
    """Only verbatim checked rows with the original review and evidence qualify."""
    root = change_dir.parent.parent.parent
    registry = root / "openspec/slices/registry.jsonl"
    if not registry.is_file():
        return set()

    def original(sha, path):
        result = subprocess.run(["git", "show", f"{sha}:{path.relative_to(root)}"],
                                cwd=root, capture_output=True)
        return result.stdout if not result.returncode else None

    accepted = set()
    try:
        for raw in registry.read_text().splitlines():
            row = json.loads(raw)
            baseline = row.get("baseline", {})
            if row["change"] != change_dir.name or baseline.get("state") != "accepted":
                continue
            sha, note = baseline["commit"], baseline["note"]
            if not re.fullmatch("[0-9a-f]{40}", sha):
                continue
            historical = original(sha, change_dir / "tasks.md") or b""
            for line in historical.decode().splitlines():
                if not CHECKED.match(line):
                    continue
                paths = [change_dir / link for link in LINK.findall(line)]
                if (len(paths) >= 2 and root / note in paths
                        and all(path.resolve().is_relative_to(change_dir.resolve())
                                and path.read_bytes() == original(sha, path) for path in paths)):
                    accepted.add((row["alias"], line))
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return set()
    return accepted


def validate_change(change_dir, spec):
    change_dir = Path(change_dir)
    out = []

    def add(level, code, where, detail):
        out.append(Finding(level, code, str(where), detail))

    docs = {}
    for name in REQUIRED:
        text = _read(change_dir / name)
        if text is None:
            add("error", "MISSING_FILE", name, "required planning file is absent")
        else:
            docs[name] = text

    req_names = []
    for cap in spec.capabilities:
        rel = f"specs/{cap}/spec.md"
        text = _read(change_dir / rel)
        if text is None:
            add("error", "MISSING_SPEC", rel, "capability spec is absent")
            continue
        docs[rel] = text
        if not ADDED.search(text):
            add("error", "NO_ADDED_HEADING", rel, "missing '## ADDED Requirements'")
        req_names.extend(_check_spec(rel, text, add))

    defined = {}
    for i, sname in enumerate(spec.sprints, 1):
        rel = f"sprints/{sname}.md"
        text = _read(change_dir / rel)
        if text is None:
            add("error", "MISSING_SPRINT", rel, "sprint brief is absent")
            continue
        docs[rel] = text
        ids = CHILD.findall(text)
        if spec.phase is not None and not ids:
            add("error", "SPRINT_NO_CHILD", rel, "no '## Pn.N<letter>' child headings")
        for cid in ids:
            if spec.phase is not None and re.fullmatch(
                    rf"P{spec.phase}\.{i}[a-z]", cid) is None:
                add("error", "UNEXPECTED_CHILD", rel, f"child {cid} does not belong in this brief")
            if cid in defined:
                add("error", "DUP_CHILD", rel, f"child {cid} already defined in {defined[cid]}")
            defined[cid] = rel
        if spec.phase is not None:
            for suffix in ("a", "b"):
                want = f"P{spec.phase}.{i}{suffix}"
                if want not in ids:
                    add("error", "SPRINT_MISSING_CHILD", rel, f"expected child heading {want}")

    if spec.phase is not None:
        for sub in (1, 2):
            for suffix in ("a", "b"):
                want = f"P{spec.phase}.{sub}{suffix}"
                if want not in defined:
                    add("error", "MISSING_CHILD", f"P{spec.phase}", f"child {want} defined nowhere")

    tasks = docs.get("tasks.md")
    if tasks is not None:
        if CHECKED.search(tasks):
            accepted = reviewed_baselines(change_dir)
            section = None
            for line in tasks.splitlines():
                if line.startswith("## "):
                    section = line[3:].split(" ")[0]
                if CHECKED.match(line):
                    if (section, line) not in accepted:
                        add("error", "TASK_CHECKED", "tasks.md", "a proposed task is marked complete")
                    accepted.discard((section, line))
        if not OPEN.search(tasks):
            add("warn", "NO_OPEN_TASKS", "tasks.md", "no unchecked '- [ ]' task found")

    trace = docs.get("traceability.md")
    if trace is not None:
        blob = _norm(trace)
        for name in req_names:
            if _norm(name) not in blob:
                add("error", "TRACE_MISSING_REQ", "traceability.md",
                    f"requirement not named: {name}")
        if spec.phase is not None:
            refs = set(CHILD_ANY.findall(trace))
            local = {c for c in refs if c.startswith(f"P{spec.phase}.")}
            for cid in sorted(local - set(defined)):
                add("error", "ORPHAN_REF", "traceability.md", f"references undefined child {cid}")
            for cid in sorted(set(defined) - local):
                add("error", "ORPHAN_CHILD", "traceability.md", f"child {cid} never referenced")
        for cid in sorted(set(CHILD_ANY.findall(trace)) - set(defined)):
            if spec.phase is None or not cid.startswith(f"P{spec.phase}."):
                _check_foreign(change_dir.parent, cid, add)

    for rel, text in docs.items():
        _check_links(change_dir, rel, text, add)
    return out


def validate_all(root):
    root = Path(root)
    out = []
    for name, spec in PLAN.items():
        change_dir = root / name
        if not change_dir.is_dir():
            out.append(Finding("error", "MISSING_CHANGE", name, "change directory absent"))
            continue
        for finding in validate_change(change_dir, spec):
            out.append(Finding(finding.level, finding.code, f"{name}/{finding.where}",
                               finding.detail))
    return out


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    root = Path(__file__).resolve().parent.parent / "openspec" / "changes"
    if args:
        findings = []
        for arg in args:
            path = Path(arg)
            spec = PLAN.get(path.name)
            if spec is None:
                findings.append(Finding("error", "UNKNOWN_CHANGE", arg,
                                        "not part of the product plan map"))
            else:
                findings.extend(validate_change(path, spec))
    else:
        findings = validate_all(root)
    for finding in findings:
        print(finding.render())
    errors = sum(1 for f in findings if f.level == "error")
    print(f"\n{errors} error(s), {len(findings) - errors} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
