#!/usr/bin/env python3
"""Verify every line the PT-0026 record quotes against the sanitized transcripts.
"""
import pathlib
import re
import sys

# Usage: verify-quotes.py <record.md> [artifact-dir]
# No path is hard-coded, so this file itself is safe to commit next to the
# artifacts it checks.
REC = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else
                   "pt0026-batched-prefill.md")
DST = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else ".")

ARTIFACTS = [
    "01-device-cell-kernel-controls-and-parity.txt",
    "02-matrix-device-and-cpu-arms.txt",
    "03-reuse-control-isolated.txt",
    "04-device-matrix-and-exactness.txt",
    "05-research-control-cell-kernel-controls.txt",
    "06-same-path-failure-transcript.txt",
    "07-head-both-arms-and-cpu-exactness.txt",
]

texts = {a: (DST / a).read_text() for a in ARTIFACTS}


def locate(needle: str):
    hits = [a for a, t in texts.items() if needle in t]
    return hits


def main() -> int:
    rec = REC.read_text().split("\n")
    # 1. Collect 4-space indented code-block lines with their record line number.
    block = [(i + 1, ln[4:]) for i, ln in enumerate(rec)
             if ln.startswith("    ") and ln.strip()]
    # Rebuild logical lines: a continuation is joined when the join is present
    # in some transcript (the record hard-wraps inside code blocks).
    logical = []
    i = 0
    while i < len(block):
        num, line = block[i]
        best = None
        acc = line.rstrip()
        accnum = num
        j = i
        while j + 1 < len(block) and block[j + 1][0] == block[j][0] + 1:
            cand = acc + " " + block[j + 1][1].strip()
            if locate(cand):
                best = cand
                acc = cand
                j += 1
            else:
                break
        logical.append((accnum, best or acc))
        i = j + 1

    # 2. Collect inline code spans, joined across a soft wrap the same way.
    out_rows, out_other = [], []
    for num, line in logical:
        hits = locate(line)
        is_row = bool(re.match(r"^(PREFILL_|test |thread '|note:|failures:|"
                               r"error:|warning: `rustilio-engine|running )", line))
        entry = (num, line, hits)
        (out_rows if is_row else out_other).append(entry)

    # 3. Inline spans the record wraps in backticks (rows quoted mid-sentence).
    # Spans may hard-wrap inside the backticks, so scan the joined text and map
    # the offset back to a record line number.
    joined = "\n".join(rec)
    inline = []
    for m in re.finditer(r"`(PREFILL_[^`]*)`", joined, re.S):
        line_no = joined.count("\n", 0, m.start()) + 1
        inline.append((line_no, " ".join(m.group(1).split())))

    print("== record rows quoted in 4-space blocks ==")
    missing = []
    for num, line, hits in out_rows:
        status = "OK  " + ",".join(h.split("-")[0] for h in hits) if hits else "MISS"
        if not hits:
            missing.append((num, line))
        print(f"{status} L{num:<4} {line[:110]}")

    print("\n== other quoted block lines (non-row: commands, notes) ==")
    for num, line, hits in out_other:
        status = "in-transcript" if hits else "not-a-transcript-row"
        print(f"{status:<20} L{num:<4} {line[:100]}")

    print("\n== inline PREFILL_ spans ==")
    for num, body in inline:
        hits = locate(body)
        print(("OK  " if hits else "MISS") + f" L{num:<4} {body[:110]}")

    print("\nMISSING:", len(missing))
    for num, line in missing:
        print(f"  L{num}: {line}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
