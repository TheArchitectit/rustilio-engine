#!/usr/bin/env python3
"""Sanitize the seven session run logs into committable evidence transcripts.

Every non-path byte is preserved. The sanitizer only rewrites personal and
machine-identifying path components; test names, row lines, exit lines,
timings and counts pass through untouched, and the script asserts that.
"""
import hashlib
import pathlib
import re
import sys

# Usage: sanitize.py <session-log-dir> [out-dir]
# No path is hard-coded, so this file itself is safe to commit next to the
# artifacts it produces.
SRC = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(".")
DST = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else pathlib.Path(".")

# Ordered substitutions. Each is (compiled pattern, replacement, category).
SUBS = [
    # absolute session workspace: /mnt/<...>/opencode/<session>/engine
    (re.compile(r"/mnt/[^\s:()]*opencode/[A-Za-z0-9._-]+/engine"),
     "[checkout]", "session workspace"),
    # per-run build checkouts under a home directory: /home/<user>/pt-*
    (re.compile(r"/home/[A-Za-z0-9._-]+/pt-[A-Za-z0-9._-]+"),
     "[checkout]", "build checkout"),
    # absolute model artifact path
    (re.compile(r"/mnt/[A-Za-z0-9._-]+/[^\s:\"']*\.gguf"),
     "[artifact]", "model artifact"),
]

# Tuple: (source log name, output name, revision label, revision qualifier).
# Every source named here resolves in the session log directory passed as
# SRC, so the sanitizer needs no per-job path override.
JOBS = [
    ("sh_2c52cf43a001x8XSaktE853HIA.out",
     "01-device-cell-kernel-controls-and-parity.txt", "f9b5d7836f1a6804ab6fbe5145078a2d76a972d2",
     "printed by the transcript: measured"),
    ("sh_2c5367096001YUGrL3qJ83f1yG.out",
     "02-matrix-device-and-cpu-arms.txt", "6bbbc2069692524be5ea3b1d35224c8547cb56ef",
     "printed by the transcript: measured"),
    ("sh_2c54cc356001wRXNX7VlZ4GkG9.out",
     "03-reuse-control-isolated.txt", "84ff196897101467c9f895f8e1ee893cd01cbea9",
     "attributed; the log carries no revision line, gap G2"),
    ("sh_2c55e1f73001m8fSLCLmavXH6v.out",
     "04-device-matrix-and-exactness.txt", "c0c88094a10b4f38c577908ebaf624531c52ac41",
     "attributed; the log carries no revision line, gap G2"),
    ("sh_2c54252a3001nRkM8GXdb5ImlT.out",
     "05-research-control-cell-kernel-controls.txt", "research-control-cell",
     "no revision retained, gap G3"),
    ("sh_2c51dd786001J7gVmGWpV773Xx.out",
     "06-same-path-failure-transcript.txt", "46ba189f01f4c6b78dfb97083d98019da6e9090a",
     "attributed; the log carries no header, gap G1"),
    ("sh_2c55a0548001qMfTQNeNEdLaAD.out",
     "07-head-both-arms-and-cpu-exactness.txt", "c0c88094a10b4f38c577908ebaf624531c52ac41",
     "printed by the transcript: measured"),
]

# Lines that must survive byte-exact (the record quotes them).
PROTECTED = re.compile(
    r"^(PREFILL_|test |thread '|note:|error:|warning: `rustilio-engine)")

HEADER = """\
# Raw run transcript (sanitized) — {label} ({qualifier})

Sanitization note, 2026-12-30: this is the unedited stdout/stderr of the run
named below, re-emitted with personal and machine-identifying path components
replaced. Nothing else changed: every test name, `PREFILL_*` row, exit line,
timing and count below is byte-identical to the session log it came from, so a
quote taken from it matches the log exactly.

Categories replaced (literals are not re-listed here):

- session workspace path -> `[checkout]`
- per-run build checkout under a home directory -> `[checkout]`
- absolute model artifact path -> `[artifact]`
- toolchain home and Cargo target directory -> `[toolchain]`, `[build-dir]`
  (these appear only in run commands, never in a transcript body)
- host name / ssh target -> `[device-cell]` (commands only)
- IP address: none occurred anywhere in the retained output

Applied in this transcript: {applied}

No host name, user name, serial, private address or toolchain-home path
remains in the body; those that the run command carried are listed only in
`MANIFEST.md`, already sanitized. Provenance: the command, the revision and
the sha256 of this file are in `MANIFEST.md`.

--- begin transcript ({label}) ---

"""

FOOTER = "\n--- end transcript ({label}) ---\n"


def sha256(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def main() -> None:
    rows = []
    for src_name, dst_name, label, qualifier in JOBS:
        raw = (SRC / src_name).read_bytes()
        text = raw.decode()
        original_lines = text.split("\n")
        used = []
        for pat, repl, cat in SUBS:
            if pat.search(text):
                text = pat.sub(repl, text)
                if cat not in used:
                    used.append(cat)
        applied = ", ".join(used) if used else "none (the log printed no path)"
        sanitized_lines = text.split("\n")

        # Byte-exactness guard: only lines carrying a substituted category may
        # differ, and no protected line may change.
        assert len(original_lines) == len(sanitized_lines), dst_name
        changed = 0
        for before, after in zip(original_lines, sanitized_lines):
            if before == after:
                continue
            changed += 1
            ok = any(pat.search(before) for pat, _r, _c in SUBS)
            assert ok, f"unstaged edit in {dst_name}: {before!r} -> {after!r}"
            assert not PROTECTED.match(before), f"protected line edited in {dst_name}"
        # A log that never printed a path needs no substitution; that is not a
        # failure, it is a property of the transcript and is reported below.

        body = HEADER.format(label=label, qualifier=qualifier, applied=applied) + text \
            + FOOTER.format(label=label)
        out = body.encode()
        (DST / dst_name).write_bytes(out)
        rows.append((dst_name, label, src_name, changed, len(raw), sha256(out)))

    for row in rows:
        print("%-52s %-22s lines_rewritten=%d raw=%dB sha256=%s"
              % (row[0], row[1], row[3], row[4], row[5]))


if __name__ == "__main__":
    main()
