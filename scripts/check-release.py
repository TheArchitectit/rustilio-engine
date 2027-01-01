#!/usr/bin/env python3
# spec: alpha-release-discipline-02, alpha-release-discipline-06, alpha-release-discipline-07, alpha-release-discipline-08, alpha-release-discipline-09, alpha-release-discipline-10, alpha-release-discipline-11, alpha-release-discipline-12, alpha-release-discipline-13, alpha-release-discipline-14, alpha-release-discipline-15, alpha-release-discipline-16, alpha-release-discipline-17, alpha-release-discipline-18, alpha-release-discipline-19, alpha-release-discipline-20, alpha-release-discipline-21, alpha-release-discipline-24, alpha-release-discipline-25
"""Offline alpha release cadence gate: local, read-only, stdlib plus Git.

Measures substantive first-parent changes after the fixed alpha base, validates
contiguous ``v0.1.0-alpha.N`` tags and each tagged commit's README release note,
checks that committed HEAD still carries the latest note, runs the prevention
test, and prints a one-line result. The prevention test must exit zero AND print
the positive 'PASS prevention gate: rows=N named_tests=N' marker with equal
counts, so a silent success cannot stand in for a real gate. ``--candidate`` is
a read-only preview: it writes nothing, creates no tag or ref, needs no network.

Usage: python3 -B scripts/check-release.py [--candidate v0.1.0-alpha.N]
"""
import json
import os
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True  # never leave a __pycache__ in the checkout
import release_notes as rn  # noqa: E402  (local helper beside this script)

BASE = "c14714639a3c10e298026248d7d398d03fc423d7"
TAG = re.compile(r"^v0\.1\.0-alpha\.([1-9][0-9]*)$")
POLICY = Path(__file__).resolve().parent / "release-policy.json"
AUTOMATED = "docs/qa/automated-runs/"
CRATE_VERSION = "0.1.0"
PREVENTION_MARKER = re.compile(r"^PASS prevention gate: rows=(\d+) named_tests=(\d+)\b", re.MULTILINE)


class Gate(Exception):
    def __init__(self, message, code=1):
        super().__init__(message)
        self.code = code


@dataclass
class Release:
    n: int
    tag: str
    commit: str
    pos: int
    changed: str
    count: int = 0


def git(args, root, text=True):
    env = dict(os.environ, GIT_OPTIONAL_LOCKS="0", GIT_NO_LAZY_FETCH="1")
    return subprocess.run(["git", "-c", "core.quotepath=false", *args], cwd=root,
                          capture_output=True, text=text, env=env)


def out(args, root):
    proc = git(args, root)
    return proc.stdout if proc.returncode == 0 else None


class Context:
    def __init__(self, root, head, revs):
        self.root, self.head, self.revs = root, head, revs
        self.ordered = list(reversed(revs[:revs.index(BASE)]))   # oldest -> newest
        self.pos = {commit: i for i, commit in enumerate(self.ordered)}
        self.parent = {revs[i]: revs[i + 1] for i in range(len(revs) - 1)}
        self._readme, self._sub = {}, {}
        self._ancestor, self._contained = {}, {}

    def ancestor(self, earlier, later):
        """True when ``earlier`` is an ancestor of (or equal to) ``later``."""
        key = (earlier, later)
        if key not in self._ancestor:
            proc = git(["merge-base", "--is-ancestor", earlier, later], self.root)
            if proc.returncode not in (0, 1):
                detail = proc.stderr.decode("utf-8", "replace").strip()
                raise Gate(f"git merge-base failed for {earlier[:12]}: {detail}", 2)
            self._ancestor[key] = proc.returncode == 0
        return self._ancestor[key]

    def line_position(self, commit):
        """Where ``commit`` arrives on the first-parent line's ancestry.

        The earliest first-parent commit that already contains ``commit``, so a
        main-side release a merge brings in is measured where it arrives. It is
        an arrival, not an order: one merge can bring several releases at one
        position. None when the commit is not an ancestor of HEAD.
        """
        if commit in self.pos:
            return self.pos[commit]
        if not self.ordered or not self.ancestor(commit, self.ordered[-1]):
            return None
        low, high = 0, len(self.ordered) - 1
        while low < high:
            middle = (low + high) // 2
            if self.ancestor(commit, self.ordered[middle]):
                high = middle
            else:
                low = middle + 1
        return low

    def first_parent(self, commit):
        """The commit's own first parent, resolved off the line when needed."""
        if commit not in self.parent:
            resolved = out(["rev-parse", "--verify", "--quiet", f"{commit}^1"], self.root)
            self.parent[commit] = resolved.strip() if resolved else None
        return self.parent[commit]

    def newly_contained(self, floor, stop):
        """Commits ``stop`` contains and ``floor`` does not, oldest first."""
        key = (floor, stop)
        if key not in self._contained:
            args = ["rev-list", "--topo-order", "--reverse", stop]
            if floor:
                args += ["--not", floor]
            proc = git(args, self.root)
            if proc.returncode != 0:
                raise Gate(f"git rev-list failed for {stop[:12]}: "
                           + proc.stderr.decode("utf-8", "replace").strip(), 2)
            self._contained[key] = proc.stdout.split()
        return self._contained[key]

    def readme(self, rev):
        if rev not in self._readme:
            proc = git(["show", f"{rev}:README.md"], self.root, text=False)
            self._readme[rev] = proc.stdout.decode("utf-8", "replace") if proc.returncode == 0 else None
        return self._readme[rev]

    def paths(self, parent, child):
        proc = git(["diff", "--no-renames", "--name-only", "-z", parent, child], self.root, text=False)
        if proc.returncode != 0:
            detail = proc.stderr.decode("utf-8", "replace").strip()
            raise Gate(f"git diff failed for {child[:12]}: {detail}", 2)
        return [item.decode("utf-8", "surrogateescape") for item in proc.stdout.split(b"\0") if item]

    def substantive(self, commit):
        """Return None when the commit counts, else the exclusion reason."""
        if commit in self._sub:
            return self._sub[commit]
        parent = self.first_parent(commit)
        paths = self.paths(parent, commit) if parent else []
        reason = None
        if not paths:
            reason = "empty"
        elif all(path.startswith(AUTOMATED) for path in paths):
            reason = "automated-log"
        elif paths == ["README.md"]:
            before = rn.strip_note_blocks(self.readme(parent) or "")
            after = rn.strip_note_blocks(self.readme(commit) or "")
            if before == after:
                reason = "readme-note"
        self._sub[commit] = reason
        return reason


def parse_args(argv):
    candidate, index = None, 0
    while index < len(argv):
        arg = argv[index]
        if arg in ("-h", "--help"):
            print(__doc__.strip())
            raise SystemExit(0)
        if arg != "--candidate" or index + 1 >= len(argv):
            raise Gate(f"unknown argument {arg!r}; the only option is --candidate"
                       if arg != "--candidate" else
                       "--candidate needs a value like v0.1.0-alpha.2", 2)
        candidate, index = argv[index + 1], index + 2
    if candidate is not None and not TAG.fullmatch(candidate):
        raise Gate(f"malformed candidate {candidate!r}; expected v0.1.0-alpha.N", 2)
    return candidate


def dirty_paths(root):
    proc = git(["status", "--porcelain", "-z", "-uno", "--no-renames"], root, text=False)
    if proc.returncode != 0:
        raise Gate("git status failed: " + proc.stderr.decode("utf-8", "replace").strip(), 2)
    return [item.decode("utf-8", "replace")[3:] for item in proc.stdout.split(b"\0") if len(item) > 3]


def load_limit():
    try:
        data = json.loads(POLICY.read_text(encoding="utf-8"))
    except OSError as exc:
        raise Gate(f"cannot read scripts/release-policy.json: {exc}", 2)
    except ValueError as exc:
        raise Gate(f"scripts/release-policy.json is not valid JSON: {exc}", 2)
    value = data.get("max_changes") if isinstance(data, dict) else None
    if isinstance(value, bool) or not isinstance(value, int) or value <= 0:
        raise Gate("scripts/release-policy.json 'max_changes' must be a positive "
                   "integer (booleans are refused; there is no CLI override)", 2)
    return value


def check_crate_version(head, root):
    proc = git(["show", f"{head}:Cargo.toml"], root, text=False)
    if proc.returncode != 0:
        raise Gate("Cargo.toml is missing at HEAD", 1)
    try:
        version = tomllib.loads(proc.stdout.decode("utf-8")).get("package", {}).get("version")
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise Gate(f"Cargo.toml at HEAD is not valid TOML: {exc}", 1)
    if version != CRATE_VERSION:
        raise Gate(f"Cargo.toml package.version is {version!r}; it must stay {CRATE_VERSION}", 1)


def run_prevention(root):
    if not (Path(root) / "tests" / "test_prevention.py").is_file():
        raise Gate("tests/test_prevention.py is missing; the release gate fails closed", 1)
    try:
        proc = subprocess.run([sys.executable or "python3", "-B", "tests/test_prevention.py"],
                              cwd=root, capture_output=True, text=True, timeout=600)
    except OSError as exc:
        raise Gate(f"could not run the prevention test: {exc}", 1)
    if proc.returncode != 0:
        tail = (proc.stdout + proc.stderr).strip().splitlines()[-6:]
        raise Gate("prevention test failed, release blocked:\n  " + "\n  ".join(tail), 1)
    match = PREVENTION_MARKER.search(proc.stdout)
    if not match:
        raise Gate("prevention test exited zero without a positive 'PASS prevention gate: "
                   "rows=N named_tests=N' marker; a silent success is not a passing gate", 1)
    rows, named = int(match.group(1)), int(match.group(2))
    if rows <= 0 or named <= 0 or rows != named:
        raise Gate(f"prevention gate marker rows={rows} named_tests={named} is not a positive, "
                   "equal count of executed named regressions", 1)


def discover_tags(ctx):
    proc = git(["for-each-ref", "--format=%(refname)", "refs/tags"], ctx.root)
    if proc.returncode != 0:
        detail = proc.stderr.strip()
        raise Gate(f"git for-each-ref failed, tags cannot be discovered: {detail}", 2)
    tags = []
    for ref in proc.stdout.splitlines():
        name = ref[len("refs/tags/"):]
        if not (name == "v0.1.0-alpha" or name.startswith("v0.1.0-alpha.")):
            continue
        match = TAG.fullmatch(name)
        if not match:
            raise Gate(f"malformed alpha tag {name!r}; expected v0.1.0-alpha.N", 1)
        commit = (out(["rev-parse", "--verify", "--quiet", ref + "^{commit}"], ctx.root)
                  or "").strip()
        if not commit:
            raise Gate(f"alpha tag {name} ({ref}) does not resolve to a commit", 1)
        tags.append((int(match.group(1)), name, commit))
    tags.sort(key=lambda item: item[0])
    seen = {}
    for number, name, _commit in tags:
        if number in seen:
            raise Gate(f"duplicate alpha number {number}: {seen[number]} and {name}", 1)
        seen[number] = name
    if tags and [item[0] for item in tags] != list(range(1, len(tags) + 1)):
        present = {item[0] for item in tags}
        missing = next(n for n in range(1, max(present) + 1) if n not in present)
        raise Gate(f"alpha tag gap: v0.1.0-alpha.{missing} is missing", 1)
    return tags


def parent_block(ctx, commit):
    """The README note block ``commit``'s first parent carries, if any (else None)."""
    parent = ctx.first_parent(commit)
    return rn.first_note(ctx.readme(parent) or "") if parent else None


def introduces_note(ctx, commit, heading):
    """True when ``commit`` carries ``heading``'s block and not the one it inherited."""
    note = rn.first_note(ctx.readme(commit) or "")
    if note is None or note.heading != heading:
        return False
    before = parent_block(ctx, commit)
    return before is None or before.block_text != note.block_text


def window_introduction(ctx, floor, stop, heading):
    """The first commit arriving at ``stop`` and not at ``floor`` that writes ``heading``."""
    return next((commit for commit in ctx.newly_contained(floor, stop)
                 if introduces_note(ctx, commit, heading)), None)


def introduction_commit(ctx, commit, heading):
    """Walk the first-parent chain back to the commit that wrote ``heading``'s block."""
    note = rn.first_note(ctx.readme(commit) or "")
    while note is not None:
        before, parent = parent_block(ctx, commit), ctx.first_parent(commit)
        if before is None or parent is None or before.block_text != note.block_text:
            return commit
        commit = parent
    return None


def note_window_refusal(ctx, commit, heading, label):
    """The refusal for a record the window did not write, naming where it came from."""
    written = introduction_commit(ctx, commit, heading)
    where = (f"the block was introduced at {written[:12]} before this window's start"
             if written else "no commit in this window wrote the block")
    return Gate(f"{label}: the note is unchanged in this window ({where}; the note is "
                "unchanged from its first parent)", 1)


def arrival_floor(ctx, previous, position):
    """Where a release starts in ancestry: its predecessor's arrival, else its predecessor's commit."""
    if previous is None:
        return None
    return ctx.ordered[previous.pos] if position > previous.pos else previous.commit


def audit_releases(ctx, tags):
    """Check every tag carries a fresh release record introduced in its window.

    The record is fresh when the block at the tag names that tag and some commit
    in the window wrote it, its Changed text differs from every earlier release's
    and, when the tag commit replaced an older block, from the text it replaced;
    where in the landing it was written is not the requirement. Arrival is a
    position, order is ancestry: one merge may bring several releases at one
    position, and the earlier tag must then be a strict ancestor of the later.
    """
    releases, prior, previous = [], set(), None
    for number, name, commit in tags:
        position = ctx.line_position(commit)
        if position is None:
            raise Gate(f"alpha tag {name} is not on the main line's ancestry after "
                       "the base (neither the first-parent line nor a main-side "
                       "tip brought in by a merge)", 1)
        if previous is not None:
            if previous.commit == commit or position < previous.pos:
                raise Gate(f"alpha tag {name} is out of order or shares a commit with a prior tag", 1)
            if not ctx.ancestor(previous.commit, commit):
                raise Gate(f"alpha tag {name} is out of order: its commit is not a "
                           "descendant of the previous tag's commit", 1)
        note, err = rn.validate_note_section(ctx.readme(commit) or "", name)
        if err:
            raise Gate(f"release {name} README: {err}", 1)
        if window_introduction(ctx, arrival_floor(ctx, previous, position),
                               commit, note.heading) is None:
            raise note_window_refusal(ctx, commit, note.heading, f"release {name} README")
        before = parent_block(ctx, commit)
        norm = rn.normalize_changed(note.changed)
        if before and before.heading != note.heading and rn.normalize_changed(before.changed) == norm:
            raise Gate(f"release {name} README: Changed reuses its parent's text", 1)
        if norm in prior:
            raise Gate(f"release {name} README: Changed reuses an earlier release's text", 1)
        prior.add(norm)
        releases.append(previous := Release(number, name, commit, position, norm))
    return releases


def arrival_window(ctx, previous, release):
    """The commits a release newly contains: its arrival minus the one before it."""
    if previous is None:
        return ctx.ordered[:release.pos + 1]
    if release.pos > previous.pos:
        return ctx.ordered[previous.pos + 1:release.pos + 1]
    return ctx.newly_contained(previous.commit, release.commit)


def window_counts(ctx, releases):
    start, total, excluded, previous = -1, 0, 0, None
    for release in releases:
        window = arrival_window(ctx, previous, release)
        release.count = sum(1 for commit in window if ctx.substantive(commit) is None)
        if release.count == 0:
            raise Gate(f"release {release.tag} has no substantive change in its window; "
                       "a tag-only or README-note-only release is not allowed", 1)
        previous, start = release, release.pos
    current = 0
    for commit in ctx.ordered:
        counts = ctx.substantive(commit) is None
        total += counts
        current += counts and ctx.pos[commit] > start
        excluded += not counts
    return current, total, excluded


def next_name(previous_n):
    return f"v0.1.0-alpha.{previous_n + 1}"


def overrun(count, limit, latest):
    target = next_name(int(latest.rsplit(".", 1)[1])) if latest else next_name(0)
    where = f"since {latest}" if latest else "after the fixed base"
    return (f"cadence overrun: count={count} {where} reached limit={limit}; "
            f"create {target} now, without rewriting history")

def recovered(releases, limit):
    return [f"release {release.tag} recovered an overrun: window count={release.count} "
            f"reached limit={limit}" for release in releases if release.count > limit]


def finish(count, total, excluded, limit, latest, head, next_tag, candidate, warnings):
    parts = ["PASS", f"count={count}", f"limit={limit}", f"remaining={max(0, limit - count)}",
             f"latest={latest or 'none'}", f"head={head}"]
    parts += ([f"next={next_tag}"] if next_tag else []) + ([f"candidate={candidate}"] if candidate else [])
    print(" ".join(parts))
    print(f"total={total} excluded={excluded}")
    for warning in warnings:
        print(f"WARNING: {warning}")
    print("NOTE: read-only preview; tagging needs separate authorization and this run wrote nothing."
          if candidate else
          "NOTE: a passing gate is not a release; human review remains required and this run wrote nothing.")
    return 0


def default_mode(ctx, releases, count, total, excluded, limit, latest):
    if releases:
        top = releases[-1]
        head_note, err = rn.validate_note_section(ctx.readme(ctx.head) or "", top.tag)
        tag_note, terr = rn.validate_note_section(ctx.readme(top.commit) or "", top.tag)
        if err or terr:
            raise Gate(f"{'HEAD' if err else 'latest tag'} README: {err or terr}", 1)
        if head_note.block_text != tag_note.block_text:
            raise Gate(f"HEAD README note no longer matches latest tag {top.tag}", 1)
        if count >= limit:
            raise Gate(overrun(count, limit, latest), 1)
        return finish(count, total, excluded, limit, latest, ctx.head,
                      next_name(top.n), None, recovered(releases, limit))
    if rn.note_headings(ctx.readme(ctx.head) or ""):
        raise Gate("README carries a '## Latest alpha:' heading before any alpha tag", 1)
    if count >= limit:
        raise Gate(overrun(count, limit, None), 1)
    return finish(count, total, excluded, limit, None, ctx.head, next_name(0), None, [])


def candidate_mode(ctx, releases, count, total, excluded, limit, candidate):
    expected = next_name(releases[-1].n if releases else 0)
    if candidate != expected:
        raise Gate(f"candidate {candidate} is out of sequence; expected {expected}", 1)
    if count == 0:
        raise Gate(f"no substantive change since {releases[-1].tag if releases else 'the base'}; "
                   "a tag-only or README-note-only release is not allowed", 1)
    note, err = rn.validate_note_section(ctx.readme(ctx.head) or "", candidate)
    if err:
        raise Gate(f"candidate README: {err}", 1)
    floor = arrival_floor(ctx, releases[-1] if releases else None, ctx.pos[ctx.head])
    if window_introduction(ctx, floor, ctx.head, note.heading) is None:
        raise note_window_refusal(ctx, ctx.head, note.heading, "candidate README")
    norm = rn.normalize_changed(note.changed)
    prior = {release.changed for release in releases}
    before = parent_block(ctx, ctx.head)
    if before and before.heading != note.heading:
        prior.add(rn.normalize_changed(before.changed))
    if norm in prior:
        raise Gate("candidate README: Changed reuses an earlier release's text", 1)
    warnings = recovered(releases, limit)
    if count >= limit:
        raise Gate(overrun(count, limit, releases[-1].tag if releases else None)
                   .replace("create ", "recover with "), 1)
    return finish(count, total, excluded, limit,
                  releases[-1].tag if releases else None, ctx.head, expected, candidate, warnings)


def main(argv):
    candidate = parse_args(argv)
    top = out(["rev-parse", "--show-toplevel"], os.getcwd())
    if not top or not top.strip():
        raise Gate("not inside a Git work tree", 2)
    root, policy_root = top.strip(), POLICY.parent.parent.resolve()
    if Path(root).resolve() != policy_root:
        raise Gate(f"this script belongs to {policy_root}, but the working tree here is "
                   f"{Path(root).resolve()}; refusing to run another checkout's prevention script", 2)
    dirty = dirty_paths(root)
    if dirty:
        raise Gate("tracked files are modified, staged or deleted; commit or discard them "
                   "first:\n  " + "\n  ".join(dirty), 2)
    if (out(["rev-parse", "--is-shallow-repository"], root) or "").strip() == "true":
        raise Gate("shallow repository; full history is required", 2)
    if git(["cat-file", "-e", BASE + "^{commit}"], root).returncode != 0:
        raise Gate(f"fixed base commit {BASE} is missing from this repository", 2)
    limit = load_limit()
    head = (out(["rev-parse", "HEAD"], root) or "").strip()
    if not head:
        raise Gate("HEAD does not resolve to a commit", 2)
    check_crate_version(head, root)
    revs = (out(["rev-list", "--first-parent", head], root) or "").split()
    if BASE not in revs:
        raise Gate(f"fixed base {BASE} is not on HEAD's first-parent line", 2)
    run_prevention(root)
    ctx = Context(root, head, revs)
    if ctx.readme(head) is None:
        raise Gate("README.md is missing at HEAD; a release tree must carry it", 1)
    legacy = rn.legacy_release_headings(ctx.readme(head))
    if legacy:
        detail = ", ".join(f"{title} at line {line}" for title, line in legacy)
        raise Gate("HEAD README contains accumulated per-release history: " + detail
                   + "; remove every legacy '## v0.1.0-alpha.N' section and keep only "
                   "the Latest alpha record plus the Release history pointer", 1)
    releases = audit_releases(ctx, discover_tags(ctx))
    count, total, excluded = window_counts(ctx, releases)
    latest = releases[-1].tag if releases else None
    if candidate is not None:
        return candidate_mode(ctx, releases, count, total, excluded, limit, candidate)
    return default_mode(ctx, releases, count, total, excluded, limit, latest)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Gate as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        sys.exit(exc.code)
