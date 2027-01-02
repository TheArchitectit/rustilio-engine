#!/usr/bin/env python3
"""Union-merge a conflicted JSON or JSONL file from git's index stages.

Usage: unionmerge.py <path>
Reads stage2 (ours/HEAD) and stage3 (theirs) from the index, merges them, and
writes the merged content to <path>. For .jsonl, unions lines (dedupe, keep
first-seen order). For .json, deep-merges: arrays whose elements carry an "id"
are unioned by id (fields within a matched id are unioned, theirs wins on true
scalar conflicts); other arrays are concatenated with dedupe; objects are
key-unioned recursively. The goal is to preserve both branches' additions.
"""
import json
import subprocess
import sys
from pathlib import Path


def stage(path, n):
    try:
        return subprocess.run(
            ["git", "show", f":{n}:{path}"],
            capture_output=True, text=True, check=True,
        ).stdout
    except subprocess.CalledProcessError:
        return None


def union_lines(a, b):
    out, seen = [], set()
    for line in (a or "").splitlines() + (b or "").splitlines():
        if line not in seen:
            seen.add(line)
            out.append(line)
    return "\n".join(out) + "\n"


def key_of(x):
    return x.get("id") if isinstance(x, dict) else None


def merge(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        out = dict(a)
        for k, v in b.items():
            if k in out:
                out[k] = merge(out[k], v)
            else:
                out[k] = v
        return out
    if isinstance(a, list) and isinstance(b, list):
        if all(key_of(x) is not None for x in a + b):
            idx = {}
            order = []
            for x in a + b:
                k = key_of(x)
                if k in idx:
                    idx[k] = merge(idx[k], x)
                else:
                    idx[k] = x
                    order.append(k)
            return [idx[k] for k in order]
        out, seen = [], set()
        for x in a + b:
            s = json.dumps(x, sort_keys=True)
            if s not in seen:
                seen.add(s)
                out.append(x)
        return out
    # scalar conflict: prefer theirs (the branch being merged in)
    return b


def main():
    path = sys.argv[1]
    ours, theirs = stage(path, 2), stage(path, 3)
    if ours is None or theirs is None:
        print(f"unionmerge: no both stages for {path}", file=sys.stderr)
        return 1
    if path.endswith(".jsonl"):
        merged = union_lines(ours, theirs)
    else:
        try:
            merged_obj = merge(json.loads(ours), json.loads(theirs))
        except json.JSONDecodeError as e:
            print(f"unionmerge: JSON parse failed for {path}: {e}", file=sys.stderr)
            return 1
        merged = json.dumps(merged_obj, indent=2, ensure_ascii=False) + "\n"
    Path(path).write_text(merged)
    print(f"unionmerge: merged {path} (ours={len(ours)}B theirs={len(theirs)}B -> {len(merged)}B)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
