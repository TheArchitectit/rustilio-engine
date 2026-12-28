#!/usr/bin/env python3
"""Run every Python suite that carries a floor, and enforce the floors.

tests/expected-counts.json holds one row per suite: the minimum number of
tests that must exist (fw-floor-01). This script is the consumer that keeps
those numbers honest: it runs each suite with unittest, and fails when a
suite is missing, errors, or has shrunk below its floor. `--update` rewrites
the rows to the counts observed now.

manifest-join (fw-manifest-join-01) keeps the rows and the tests/test_*.py
filenames in sync; this script keeps the rows and reality in sync. Wired
into scripts/check-local.sh and the CI gates job, so a suite that is
advertised is always reachable.

Exit codes: 0 every floor holds | 1 a suite failed or shrank | 2 usage.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FLOORS = REPO / "tests" / "expected-counts.json"


def run_suite(name):
    """Run one suite; returns (count, returncode, summary_line, tail)."""
    env = dict(os.environ)
    env["PYTHONPATH"] = os.pathsep.join([str(REPO / "tests"), str(REPO)])
    p = subprocess.run([sys.executable, "-m", "unittest", "tests.%s" % name],
                       cwd=str(REPO), capture_output=True, text=True, env=env)
    out = (p.stderr or "") + (p.stdout or "")
    tail = out.strip().splitlines()
    summary = tail[-1] if tail else "no output"
    m = re.search(r"Ran (\d+) tests?", out)
    return (int(m.group(1)) if m else 0), p.returncode, summary, tail


def main(argv=None):
    argv = argv if argv is not None else sys.argv[1:]
    if argv and argv != ["--update"]:
        print("usage: gen_floors.py [--update]", file=sys.stderr)
        return 2
    doc = json.loads(FLOORS.read_text(encoding="utf-8"))
    counts, failed = {}, 0
    for name in sorted(doc):
        count, rc, summary, tail = run_suite(name)
        counts[name] = count
        floor = doc[name]
        if rc != 0:
            print("test-floor: FAIL %s — %s" % (name, summary))
            # a failing suite must say why in the same log, not only in a
            # discarded capture. Bounded so an error dump cannot flood CI.
            for line in tail[-40:]:
                print("test-floor:   | " + line)
            failed += 1
        elif count < floor:
            print("test-floor: FAIL %s — %d collected < floor %d"
                  % (name, count, floor))
            failed += 1
        else:
            print("test-floor: ok %s — %d tests (floor %d)" % (name, count, floor))
    if argv:
        FLOORS.write_text(json.dumps(counts, indent=2, sort_keys=True) + "\n",
                          encoding="utf-8")
        print("test-floor: updated %s" % FLOORS.relative_to(REPO))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
