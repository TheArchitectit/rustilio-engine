#!/usr/bin/env python3
"""README release-note parsing for scripts/check-release.py.

Only visible ATX headings count: a heading inside a fenced code block or an HTML
comment is never accepted as a release note. The release block is the level-2
heading ``## Latest alpha: v0.1.0-alpha.N`` followed by exactly two plain
fields, ``Changed:`` then ``Verify:``, bounded by the next level-2 heading.

Field text must be real prose. HTML-comment markup is refused outright so a
hidden ``<!-- ... -->`` payload cannot stand in for a change; the value is then
judged on its visible words. Placeholder summaries, bare versions (with or
without surrounding punctuation) and ``bump version`` templates are rejected,
while short concrete summaries like ``Update the loader`` are retained.
``normalize_changed`` folds case, punctuation and standalone semver so cosmetic
variants of one summary compare equal for the reuse checks.
"""
import re
from dataclasses import dataclass

PREFIX = "Latest alpha:"
ATX = re.compile(r"^( {0,3})(#{1,6})[ \t]+(.*?)[ \t]*$")
FENCE = re.compile(r"^( {0,3})(`{3,}|~{3,})(.*)$")
CLOSE = re.compile(r"[ \t]+#+[ \t]*$")
# A standalone semantic version, not a fragment of a longer token.
SEMVER = re.compile(
    r"(?<![0-9A-Za-z])v?\d+\.\d+\.\d+(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?(?![0-9A-Za-z])")
WORD = re.compile(r"[A-Za-z0-9]+")
SEMVER_TOKEN = "0semver0"
LEGACY_RELEASE = re.compile(r"v0\.1\.0-alpha\.[1-9][0-9]*")
# Words that carry no content on their own; a summary made only of these plus a
# version is a version-bump template, not a recorded change.
FILLER = {"bump", "bumped", "version", "versions", "the", "a", "an"}
PLACEHOLDERS = {
    "todo", "tbd", "fixme", "xxx", "n/a", "na", "none", "null", "nil",
    "placeholder", "pending", "change", "changed", "summary", "release", "wip",
}


@dataclass(frozen=True)
class Note:
    heading: str
    changed: str
    verify: str
    block_text: str


def _blank_comments(text):
    """Replace HTML comment bytes with spaces, keeping newlines and offsets."""
    out = list(text)
    i, n, inside = 0, len(text), False
    while i < n:
        if inside:
            if text.startswith("-->", i):
                for k in range(i, i + 3):
                    out[k] = " "
                inside, i = False, i + 3
            else:
                if out[i] != "\n":
                    out[i] = " "
                i += 1
        elif text.startswith("<!--", i):
            for k in range(i, i + 4):
                out[k] = " "
            inside, i = True, i + 4
        else:
            i += 1
    return "".join(out)


def _scan(text):
    """Return (raw_lines, per_line_visible, [(level, title, line_index)])."""
    cleaned = _blank_comments(text)
    raw = text.split("\n")
    lines = cleaned.split("\n")
    visible = [True] * len(lines)
    fence = None
    for idx, line in enumerate(lines):
        match = FENCE.match(line)
        if fence is None:
            if match:
                fence = (match.group(2)[0], len(match.group(2)))
                visible[idx] = False
            continue
        visible[idx] = False
        if match and match.group(2)[0] == fence[0] and len(match.group(2)) >= fence[1]:
            if match.group(3).strip() == "":
                fence = None
    headings = []
    for idx, line in enumerate(lines):
        if not visible[idx]:
            continue
        match = ATX.match(line)
        if match:
            headings.append((len(match.group(2)), CLOSE.sub("", match.group(3)).strip(), idx))
    return raw, visible, headings


def _section_end(headings, line):
    for level, _title, idx in headings:
        if idx > line and level <= 2:
            return idx
    return None


def note_headings(text):
    """Visible level-2 headings that begin with the release-note prefix."""
    return [(lvl, title, idx) for lvl, title, idx in _scan(text)[2]
            if lvl == 2 and title.startswith(PREFIX)]


def legacy_release_headings(text):
    """Visible old per-release headings as (title, one-based line number)."""
    return [(title, idx + 1) for level, title, idx in _scan(text)[2]
            if level == 2 and LEGACY_RELEASE.fullmatch(title)]


def _extract(text, expected):
    raw, _visible, headings = _scan(text)
    notes = [(title, idx) for lvl, title, idx in headings
             if lvl == 2 and title.startswith(PREFIX)]
    label = expected or "v0.1.0-alpha.N"
    if not notes:
        return None, f"missing a visible '## {PREFIX} {label}' heading"
    if len(notes) > 1:
        return None, f"expected one '## {PREFIX}' heading, found {len(notes)}"
    title, line = notes[0]
    if expected is not None and title != f"{PREFIX} {expected}":
        return None, f"heading is '## {title}', expected '## {PREFIX} {expected}'"
    block = raw[line:_section_end(headings, line)]
    body = block[1:]
    positions = [idx for idx, ln in enumerate(body) if ln.strip()]
    if len(positions) != 2:
        return None, f"note needs exactly two fields, found {len(positions)} non-blank line(s)"
    if positions[1] - positions[0] < 2:
        return None, "note fields 'Changed:' and 'Verify:' need a blank line between them"
    fields = [body[positions[0]], body[positions[1]]]
    if not fields[0].startswith("Changed:"):
        return None, "first note field must be plain 'Changed:'"
    if not fields[1].startswith("Verify:"):
        return None, "second note field must be plain 'Verify:'"
    changed = fields[0][len("Changed:"):].strip()
    verify = fields[1][len("Verify:"):].strip()
    for value, name in ((changed, "Changed"), (verify, "Verify")):
        problem = _bad_text(value, name, expected)
        if problem:
            return None, problem
    return Note(title, changed, verify, "\n".join(block).strip()), None


def validate_note_section(text, tag):
    """Strict check of the note for ``tag``; returns (Note, None) or (None, error)."""
    return _extract(text, tag)


def first_note(text):
    """Lenient single-note read used only to compare against a parent commit."""
    return _extract(text, None)[0]


def strip_note_blocks(text):
    """Raw text with every visible release-note block removed (for diff exclusion)."""
    raw, _visible, headings = _scan(text)
    drop = set()
    for level, title, line in headings:
        if level == 2 and title.startswith(PREFIX):
            end = _section_end(headings, line)
            drop.update(range(line, len(raw) if end is None else end))
    return "\n".join(line for idx, line in enumerate(raw) if idx not in drop)


def normalize_changed(value):
    """Fold case, punctuation and standalone versions so cosmetic variants match."""
    text = _blank_comments(value).lower()
    text = SEMVER.sub(f" {SEMVER_TOKEN} ", text)
    return " ".join(WORD.findall(text))


def _bad_text(value, field, expected):
    raw = value.strip()
    if not raw:
        return f"{field} text is empty"
    if "<!--" in raw:
        return f"{field} text carries hidden HTML comment markup"
    visible = _blank_comments(raw).strip()
    if not visible:
        return f"{field} text is hidden in markup"
    low = visible.lower()
    if low in PLACEHOLDERS or low.startswith("todo") or low.startswith("tbd"):
        return f"{field} text is a placeholder"
    words = WORD.findall(visible)
    if len(words) < 2 or len(visible) < 6:
        return f"{field} text is too trivial to record a change"
    content = [word.lower() for word in WORD.findall(SEMVER.sub(" ", visible))]
    if not content or all(word in FILLER for word in content):
        if expected and low == expected.lower():
            return f"{field} text is only a version"
        return f"{field} text is only a version or bump template"
    return None
