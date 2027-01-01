#!/usr/bin/env python3
# spec: product-evidence-19
"""product-evidence-19

Refuse a mismatch between the gate coverage table and the gate list.

The gate runner selects gates from two places: the suite manifest in the
pinned tooling checkout, and the repository-local gates the runner script
adds by name. The coverage table must name each of those gates exactly
once, and nothing else. A gate that cannot run must carry a blocker and its
owner, so it is reported and never dropped.

Exit 0: the table and the gate list agree, and every gate that cannot run
is explained. Exit 1: a mismatch. Exit 2: an input could not be read, so
the result is NOT_RUN rather than a pass.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path


def read_json(path: Path) -> dict:
    return json.loads(path.read_text())


def suite_gates(suite_path: Path) -> list[str]:
    suite = read_json(suite_path)
    gates = suite.get("gates") if isinstance(suite, dict) else suite
    if not isinstance(gates, list):
        raise ValueError(f"{suite_path}: no gate list")
    ids = [g["id"] if isinstance(g, dict) else g for g in gates]
    if len(set(ids)) != len(ids):
        raise ValueError(f"{suite_path}: a gate id repeats")
    return ids


def local_gates(runner_path: Path) -> list[str]:
    """Gates the runner adds by name, outside the suite manifest."""
    found: list[str] = []
    for line in runner_path.read_text().splitlines():
        m = re.fullmatch(r"\s*GATE_IDS\+=\(([A-Za-z0-9_-]+)\)\s*", line)
        if m:
            found.append(m.group(1))
    return sorted(set(found))


def check(coverage: dict, suite_path: Path, runner_path: Path) -> tuple[int, list[str]]:
    problems: list[str] = []
    entries = coverage.get("entries")
    if not isinstance(entries, list) or not entries:
        return 1, ["the coverage table has no entries"]

    ids = [e.get("id") for e in entries]
    if len(set(ids)) != len(ids):
        problems.append("a gate id repeats in the coverage table")
    for e in entries:
        for key in ("id", "form", "status"):
            if not e.get(key):
                problems.append(f"an entry has no {key}")
        if e.get("status") != "runs":
            for key in ("blocker", "owner"):
                if not e.get(key):
                    problems.append(f"{e.get('id')}: cannot run and names no {key}")

    expected = sorted(set(suite_gates(suite_path)) | set(local_gates(runner_path)))
    listed = sorted(i for i in ids if i)
    for missing in sorted(set(expected) - set(listed)):
        problems.append(f"gate {missing} is run here and has no entry in the coverage table")
    for extra in sorted(set(listed) - set(expected)):
        problems.append(f"entry {extra} names a gate the runner cannot select")

    return (1 if problems else 0), problems


def main(argv: list[str] | None = None) -> int:
    root = Path(__file__).resolve().parents[1]
    devgate = Path(__import__("os").environ.get("DEVGATE_ROOT", root / ".devgate"))
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--coverage", type=Path, default=root / ".guardrails" / "gate-coverage.json")
    parser.add_argument("--suite", type=Path, default=devgate / ".guardrails" / "openspec-gate-suite.json")
    parser.add_argument("--runner", type=Path, default=root / "scripts" / "run-aiggp-gates.sh")
    args = parser.parse_args(argv)
    try:
        coverage = read_json(args.coverage)
    except FileNotFoundError:
        print(f"FAIL: the gate coverage table is missing: {args.coverage}")
        return 1
    except (OSError, json.JSONDecodeError) as error:
        print(f"FAIL: the gate coverage table could not be read: {error}")
        return 1
    if not args.suite.is_file():
        # The suite manifest lives in the pinned tooling checkout. Without it
        # there is no gate list to compare, so this is NOT_RUN, never a pass.
        print(f"NOT_RUN: the gate suite is not available at {args.suite}")
        return 2
    try:
        rc, problems = check(coverage, args.suite, args.runner)
    except FileNotFoundError as error:
        print(f"FAIL: a gate coverage input is missing: {error}")
        return 1
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(f"FAIL: gate coverage could not be read: {error}")
        return 1
    if rc:
        print("FAIL: gate coverage does not match the gate list")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("PASS: gate coverage matches the gate list; every gate that cannot run is explained")
    return 0


if __name__ == "__main__":
    sys.exit(main())
