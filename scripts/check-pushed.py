#!/usr/bin/env python3
# spec: product-evidence-18
"""Refuse a check run on work that exists only locally.

A check run (tests, gates, a build, a device or model run) is only
evidence for a commit that already exists somewhere other than this
checkout. Work that has not been committed and pushed can be lost with
the checkout, and a result measured on it cannot be reproduced. This gate
fails closed when:

* the checkout has tracked changes, staged changes or untracked files;
* the checked-out commit is not on any branch's remote;
* a remote branch that exists locally has a local tip the remote does not
  have.

Run it before any check sequence. Exits 0 when every local commit is on
its remote, 1 when it is not, and 2 when it could not tell.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path


def git(root: Path, *args: str) -> str:
    return subprocess.check_output(
        ["git", "-C", str(root), *args], text=True, stderr=subprocess.STDOUT
    ).strip()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", default=".", type=Path)
    args = parser.parse_args(argv)
    root: Path = args.repo.resolve()
    try:
        status = git(root, "status", "--porcelain", "--untracked-files=all")
        head = git(root, "rev-parse", "HEAD")
    except subprocess.CalledProcessError as error:
        print(f"FAIL: could not read the checkout: {error.output.strip()}")
        return 2

    problems: list[str] = []
    if status:
        first = status.splitlines()[0]
        problems.append(f"the checkout has local changes (first: {first!r})")

    try:
        branches = git(
            root,
            "for-each-ref",
            "--format=%(refname:short) %(upstream:short) %(upstream:track)",
            "refs/heads",
        )
    except subprocess.CalledProcessError as error:
        print(f"FAIL: could not list branches: {error.output.strip()}")
        return 2
    for line in branches.splitlines():
        parts = line.split(None, 2)
        if len(parts) < 2 or not parts[1]:
            continue
        local, upstream = parts[0], parts[1]
        track = parts[2] if len(parts) > 2 else ""
        if "ahead" in track or "gone" in track:
            problems.append(f"branch {local} has commits its remote {upstream} does not")

    # The checked-out commit itself must be on a remote-tracking ref. A
    # detached or unpushed tip is local-only even when every branch is clean.
    try:
        contains = git(root, "branch", "-r", "--contains", head)
    except subprocess.CalledProcessError as error:
        print(f"FAIL: could not tell which remote branches hold {head[:12]}: {error.output.strip()}")
        return 2
    if not contains:
        problems.append(f"commit {head[:12]} is not on any remote branch")

    if problems:
        print("FAIL: local-only work; commit and push before running checks")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"PASS: {head[:12]} is pushed; the checkout is clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())
