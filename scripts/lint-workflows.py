#!/usr/bin/env python3
# Workflow lint for this repository's self-hosted lane workflows.
#
# Item gate for queue item 26 ("workflows/docs ... workflow lint"). It is a
# static policy check, not a replacement for the YAML parser: it exists because
# this private repository has no GitHub-hosted minutes and a workflow that pins
# nothing, targets an unprovisioned label or hides a NOT_RUN cell is a silent
# failure on a self-hosted fleet.
#
# Checks, per .github/workflows/*.yml:
#   1. parses as YAML, and the top level carries name, on, permissions, jobs
#   2. permissions is read-only (`contents: read`); no write scope anywhere
#   3. triggers are an allowlist: push, pull_request, workflow_dispatch,
#      schedule. `pull_request_target` is refused outright.
#   4. `schedule` is allowed only in drift-scan.yml. Every other workflow in this
#      repository must be empty of schedules: a scheduled job with no runner is
#      noise, and a device lane must never wake up on a timer.
#   5. every job has runs-on on this repository's self-hosted lanes plus a
#      timeout-minutes, and the lane matches the file (GPU lane vs CPU lane)
#   6. every `uses:` is pinned to a 40-hex commit SHA, never a tag
#   7. every repository script a step invokes exists on disk
#   8. any step whose shell references `.devgate/` must say NOT_RUN in that same
#      step — this branch has no DevGate tree, and a step that cannot run must
#      record that fact instead of reading as green
#
# Dependency: PyYAML. The CI job installs it pinned if it is absent; the lane
# image requirement is recorded in docs/ci.md.
#
# The driver install/load needle list deliberately lives in
# tests/driver_lane_policy.rs, not here: that test scans scripts/ and
# .github/workflows/ for those literals, so repeating them in this file would
# make the linter trip its own policy.

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

try:
    import yaml
except ModuleNotFoundError:  # pragma: no cover - installation path is CI's job
    sys.stderr.write("workflow lint: PyYAML is missing (python3 -m pip install pyyaml==6.0.5)\n")
    raise SystemExit(3)

ALLOWED_TRIGGERS = {"push", "pull_request", "workflow_dispatch", "schedule"}
REFUSED_TRIGGERS = {"pull_request_target"}
SCHEDULE_ALLOWED = {"drift-scan.yml"}
LANES = {"devgate-rustilio", "gpu-nvdriver"}
GPU_LANE = "gpu-nvdriver"
GPU_FILES = {"cuda-nvdriver.yml"}
SHA_PIN = re.compile(r"^[^@\s]+@[0-9a-f]{40}$")
SCRIPT_REF = re.compile(
    r"(?<![\w./$-])((?:\./)?(?:scripts|ops|tests)/[A-Za-z0-9_./-]+\.(?:sh|py|mjs|js))"
)


class Loader(yaml.SafeLoader):
    """SafeLoader without YAML 1.1 boolean resolution.

    `on:` is a key, not `True`. Leaving the bool resolver in place is the classic
    way a workflow linter checks a document it cannot see.
    """


for _ch, _rules in list(Loader.yaml_implicit_resolvers.items()):
    Loader.yaml_implicit_resolvers[_ch] = [
        (tag, rx) for tag, rx in _rules if tag != "tag:yaml.org,2002:bool"
    ]


def load(path: Path):
    with path.open("r", encoding="utf-8") as handle:
        return yaml.load(handle, Loader=Loader)


def triggers(doc) -> set[str]:
    on = doc.get("on")
    if isinstance(on, str):
        return {on}
    if isinstance(on, dict):
        return set(on)
    if isinstance(on, list):
        return set(str(item) for item in on)
    return set()


def walk_strings(node, trail="steps"):
    """Yield (trail, text) for every string in a nested structure."""
    if isinstance(node, str):
        yield trail, node
    elif isinstance(node, dict):
        for key, value in node.items():
            yield from walk_strings(value, f"{trail}.{key}")
    elif isinstance(node, list):
        for index, value in enumerate(node):
            yield from walk_strings(value, f"{trail}[{index}]")


def lint_file(path: Path, root: Path) -> list[str]:
    findings: list[str] = []
    name = path.name

    def bad(trail: str, message: str) -> None:
        findings.append(f"{name}: {trail}: {message}")

    try:
        doc = load(path)
    except yaml.YAMLError as exc:
        return [f"{name}: does not parse as YAML: {exc.__class__.__name__}"]

    if not isinstance(doc, dict):
        return [f"{name}: top level is not a mapping"]

    for key in ("name", "on", "permissions", "jobs"):
        if key not in doc:
            bad("top", f"missing required key `{key}`")
    if findings:
        return findings

    if not isinstance(doc["name"], str) or not doc["name"].strip():
        bad("top", "`name` is empty")

    perms = doc["permissions"]
    if not isinstance(perms, dict):
        bad("permissions", "must be a mapping with `contents: read`")
    else:
        if perms.get("contents") != "read":
            bad("permissions", f"`contents` must be `read`, got {perms.get('contents')!r}")
        for scope, value in perms.items():
            if value == "write":
                bad("permissions", f"`{scope}: write` is refused on this fleet")

    on = triggers(doc)
    for trigger in sorted(on & REFUSED_TRIGGERS):
        bad("on", f"`{trigger}` is refused: it runs with a write token on untrusted code")
    for trigger in sorted(on - ALLOWED_TRIGGERS - REFUSED_TRIGGERS):
        bad("on", f"`{trigger}` is not in the trigger allowlist {sorted(ALLOWED_TRIGGERS)}")
    if "schedule" in on and name not in SCHEDULE_ALLOWED:
        bad("on", "`schedule` is allowed only in drift-scan.yml; a timer here is noise or a device wake-up")
    if not on:
        bad("on", "no trigger parsed")

    jobs = doc["jobs"]
    if not isinstance(jobs, dict) or not jobs:
        bad("jobs", "must be a non-empty mapping")
        return findings

    want_lane = GPU_LANE if name in GPU_FILES else "devgate-rustilio"
    for job_id, job in jobs.items():
        if not isinstance(job, dict):
            bad(f"jobs.{job_id}", "is not a mapping")
            continue
        runs_on = job.get("runs-on")
        labels = [runs_on] if isinstance(runs_on, str) else (runs_on or [])
        if not isinstance(labels, list) or not labels:
            bad(f"jobs.{job_id}", "missing `runs-on`")
        else:
            labels = [str(label) for label in labels]
            if "self-hosted" not in labels:
                bad(f"jobs.{job_id}", f"`runs-on` must include `self-hosted`, got {labels}")
            languages = set(labels) & LANES
            if languages != {want_lane}:
                bad(
                    f"jobs.{job_id}",
                    f"lane labels {sorted(languages)} do not match {want_lane!r} for {name}",
                )
        timeout = job.get("timeout-minutes")
        if not isinstance(timeout, int) or timeout <= 0:
            bad(f"jobs.{job_id}", "missing a positive integer `timeout-minutes`")

        for trail, text in walk_strings(job, f"jobs.{job_id}"):
            if trail.endswith(".uses"):
                if not SHA_PIN.match(text.strip()):
                    bad(trail, f"`uses: {text}` is not pinned to a 40-hex commit SHA")
            for ref in SCRIPT_REF.findall(text):
                if ref.startswith(".devgate/"):
                    continue
                if not (root / ref).is_file():
                    bad(trail, f"references a script that does not exist: {ref}")

        steps = job.get("steps") or []
        if not isinstance(steps, list) or not steps:
            bad(f"jobs.{job_id}", "has no steps")
            continue
        for index, step in enumerate(steps):
            if not isinstance(step, dict):
                continue
            run = step.get("run")
            if isinstance(run, str) and ".devgate/" in run and "NOT_RUN" not in run:
                bad(
                    f"jobs.{job_id}.steps[{index}]",
                    "runs a `.devgate/` script without recording NOT_RUN in the same step",
                )

    return findings


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Lint this repository's lane workflows.")
    parser.add_argument("--root", default=str(Path(__file__).resolve().parent.parent))
    parser.add_argument("--workflows", default=None, help="override the workflow directory")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    workflows = Path(args.workflows) if args.workflows else root / ".github/workflows"
    if not workflows.is_dir():
        sys.stderr.write(f"workflow lint: no workflow directory at {workflows}\n")
        return 3

    files = sorted(workflows.glob("*.yml")) + sorted(workflows.glob("*.yaml"))
    if not files:
        sys.stderr.write(f"workflow lint: no workflows in {workflows}\n")
        return 3

    findings: list[str] = []
    jobs = 0
    for path in files:
        findings.extend(lint_file(path, root))
        try:
            doc = load(path)
            if isinstance(doc, dict) and isinstance(doc.get("jobs"), dict):
                jobs += len(doc["jobs"])
        except yaml.YAMLError:
            pass

    if findings:
        for finding in findings:
            print(f"FAIL {finding}")
        print(f"workflow lint: {len(files)} workflow(s), {jobs} job(s), {len(findings)} finding(s)")
        return 1

    print(f"workflow lint: {len(files)} workflow(s), {jobs} job(s), 0 findings")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
