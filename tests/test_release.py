# completion audit wiring (2027-01-01): requirements this file proves.
# spec: alpha-release-discipline-06, alpha-release-discipline-07, alpha-release-discipline-08, alpha-release-discipline-09, alpha-release-discipline-10, alpha-release-discipline-11, alpha-release-discipline-12, alpha-release-discipline-13, alpha-release-discipline-14, alpha-release-discipline-15, alpha-release-discipline-16, alpha-release-discipline-17, alpha-release-discipline-18, alpha-release-discipline-19, alpha-release-discipline-20, alpha-release-discipline-02, alpha-release-discipline-22, alpha-release-discipline-23, alpha-release-discipline-24, alpha-release-discipline-25
#   alpha-release-discipline-06 - dirty tree, shallow clone and missing base are refused
#   alpha-release-discipline-07 - candidate mode reports without writing release state
#   alpha-release-discipline-08 - only nonempty first-parent changes are counted, merges once
#   alpha-release-discipline-09 - an empty window is not a release
#   alpha-release-discipline-10 - the cadence limit fails closed at the threshold
#   alpha-release-discipline-11 - every window is evaluated and there is no CLI override
#   alpha-release-discipline-12 - a closed over-limit window is recorded, never rewritten
#   alpha-release-discipline-13 - contiguous first-parent tags, merge-brought tags in order
#   alpha-release-discipline-14 - the tag set comes from git, gaps and off-line tags are refused
#   alpha-release-discipline-15 - an alpha label never moves the crate version
#   alpha-release-discipline-16 - the HEAD release block matches the latest tag
#   alpha-release-discipline-17 - each release carries its own summary on its tagged commit
#   alpha-release-discipline-18 - placeholder, cosmetic and recycled summaries are refused
#   alpha-release-discipline-19 - no release heading before the first tag
#   alpha-release-discipline-20 - candidate mode validates the committed HEAD and writes nothing
#   alpha-release-discipline-02 - the release gate runs the prevention test and blocks on failure
#   alpha-release-discipline-22 - the moved lane draft stays inert
#   alpha-release-discipline-23 - the gate refuses a cross-repo script and adds no release
#   alpha-release-discipline-24 - no tag, release or write and no external enforcement claim
#   alpha-release-discipline-25 - README release history is latest-only at every cut

#!/usr/bin/env python3
"""Black-box tests for scripts/check-release.py on temporary Git repositories."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

AUDIT = Path(__file__).resolve().parent.parent
SOURCE_SCRIPT = AUDIT / "scripts" / "check-release.py"
BASE_LITERAL = "c14714639a3c10e298026248d7d398d03fc423d7"
VERIFY = "python3 -B tests/test_release.py passes on the fixture repository."
NOTE = (
    "# Fixture\n\nNo release yet.\n\n## Latest alpha: {tag}\n"
    "Changed: {changed}\n\nVerify: {verify}\n"
)
STUB_OK = (
    "import sys\n"
    "print('PASS prevention gate: rows=1 named_tests=1 registry=AIGGP append_only=clean')\n"
    "sys.exit(0)\n"
)


def install_files(root: Path, base: str, policy: str, prevention: str | None) -> None:
    scripts = root / "scripts"
    scripts.mkdir(parents=True, exist_ok=True)
    text = SOURCE_SCRIPT.read_text(encoding="utf-8")
    if BASE_LITERAL not in text:
        raise AssertionError("check-release.py lost its BASE literal")
    (scripts / "check-release.py").write_text(
        text.replace(BASE_LITERAL, base), encoding="utf-8"
    )
    helper = SOURCE_SCRIPT.parent / "release_notes.py"
    if helper.is_file():
        shutil.copy(helper, scripts / "release_notes.py")
    (scripts / "release-policy.json").write_text(policy, encoding="utf-8")
    path = root / "tests" / "test_prevention.py"
    path.parent.mkdir(parents=True, exist_ok=True)
    if prevention is None:
        path.unlink(missing_ok=True)
    else:
        path.write_text(prevention, encoding="utf-8")


class Fixture:
    def __init__(self, root: Path) -> None:
        self.root = root
        root.mkdir(parents=True, exist_ok=True)
        self.env = os.environ.copy()
        self.env.update(
            GIT_CONFIG_NOSYSTEM="1",
            GIT_CONFIG_GLOBAL=str(root.parent / "gitconfig"),
            GIT_AUTHOR_NAME="Fixture",
            GIT_AUTHOR_EMAIL="fixture@example.invalid",
            GIT_COMMITTER_NAME="Fixture",
            GIT_COMMITTER_EMAIL="fixture@example.invalid",
            GIT_TERMINAL_PROMPT="0",
        )
        self.env.pop("GIT_DIR", None)
        self.env.pop("GIT_WORK_TREE", None)
        (root.parent / "gitconfig").write_text("", encoding="utf-8")
        self.git("init", "-q", "-b", "main")
        self.write("Cargo.toml", '[package]\nname = "fixture"\nversion = "0.1.0"\n')
        self.write("README.md", "# Fixture\n\nNo release yet.\n")
        self.commit("root", "Cargo.toml", "README.md")
        self.write("src/base.txt", "base\n")
        self.commit("base", "src/base.txt")
        self.base = self.rev()
        self.install()

    def git(self, *args: str, check: bool = True) -> subprocess.CompletedProcess:
        proc = subprocess.run(
            ["git", "-C", str(self.root), *args],
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if check and proc.returncode != 0:
            raise AssertionError(proc.stderr.decode("utf-8", "replace"))
        return proc

    def rev(self, ref: str = "HEAD") -> str:
        return self.git("rev-parse", ref).stdout.decode().strip()

    def write(self, rel: str, text: str) -> None:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def commit(self, message: str, *paths: str) -> None:
        if paths:
            self.git("add", "--", *paths)
        self.git("commit", "-qm", message)

    def empty(self, message: str) -> None:
        self.git("commit", "--allow-empty", "-qm", message)

    def change(self, rel: str, message: str | None = None) -> None:
        self.write(rel, "change\n")
        self.commit(message or rel, rel)

    def note(self, number: int, changed: str, verify: str = VERIFY) -> None:
        self.write(
            "README.md",
            NOTE.format(tag=f"v0.1.0-alpha.{number}", changed=changed, verify=verify),
        )
        self.commit(f"note {number}", "README.md")

    def tag(self, name: str, annotated: bool = False, rev: str = "HEAD") -> None:
        if annotated:
            self.git("tag", "-a", name, "-m", name, rev)
        else:
            self.git("tag", name, rev)

    def install(
        self,
        base: str | None = None,
        policy: str = '{"max_changes": 5}',
        prevention: str | None = STUB_OK,
    ) -> None:
        install_files(self.root, base or self.base, policy, prevention)

    def run(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, "-B", "scripts/check-release.py", *args],
            cwd=str(self.root),
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )


class GateCase(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="release-gate-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.fx = Fixture(self.tmp / "repo")

    def fresh(self) -> Fixture:
        path = Path(tempfile.mkdtemp(prefix="repo-", dir=self.tmp)) / "repo"
        return Fixture(path)

    def assertPass(self, proc: subprocess.CompletedProcess) -> None:
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("PASS", proc.stdout)

    def assertFail(self, proc: subprocess.CompletedProcess, *words: str) -> None:
        output = proc.stdout + proc.stderr
        self.assertNotEqual(proc.returncode, 0, output)
        self.assertIn("FAIL", output)
        for word in words:
            self.assertIn(word, output)


class TestMergedTopology(GateCase):
    """The mandated merge-before-land flow must not red the gate forever.

    A tag cut on main arrives on a work branch as a merge's second parent, and
    finish-work then fast-forwards main to that branch tip, so the tag is an
    ancestor of HEAD but never a first-parent commit. Ancestry is the rule.
    """

    def test_merge_brought_release_passes(self) -> None:
        fx = self.fx
        fx.git("checkout", "-q", "-b", "work")
        fx.change("src/work.txt")
        fx.git("checkout", "-q", "main")
        fx.change("src/one.txt")
        fx.note(1, "Add the first substantive fixture change and its release note.")
        fx.tag("v0.1.0-alpha.1")
        fx.git("checkout", "-q", "work")
        fx.git("merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
        fx.change("src/three.txt")
        fx.note(2, "Add the second substantive fixture change on the work branch.")
        fx.tag("v0.1.0-alpha.2")
        fx.git("checkout", "-q", "main")
        fx.git("merge", "--ff-only", "work")
        proc = fx.run()
        self.assertPass(proc)
        self.assertIn("latest=v0.1.0-alpha.2", proc.stdout)

    def test_merge_brought_tag_with_a_stale_note_is_refused(self) -> None:
        fx = self.fx
        fx.git("checkout", "-q", "-b", "work")
        fx.change("src/work.txt")
        fx.git("checkout", "-q", "main")
        fx.change("src/one.txt")
        fx.note(1, "Add the first substantive fixture change and its release note.")
        fx.tag("v0.1.0-alpha.1")
        fx.git("checkout", "-q", "work")
        fx.git("merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
        fx.change("src/three.txt")
        fx.tag("v0.1.0-alpha.2")
        fx.git("checkout", "-q", "main")
        fx.git("merge", "--ff-only", "work")
        self.assertFail(fx.run(), "release v0.1.0-alpha.2 README")

    def arrivals(self, fx) -> dict:
        """Where each tag arrives on the first-parent line (the earliest container)."""
        line = list(reversed(fx.git("rev-list", "--first-parent", "HEAD").stdout.decode().split()))
        return {
            name: next(index for index, rev in enumerate(line)
                        if fx.git("merge-base", "--is-ancestor", fx.rev(name), rev,
                                  check=False).returncode == 0)
            for name in ("v0.1.0-alpha.1", "v0.1.0-alpha.2")
        }

    def test_two_releases_in_one_merge_are_accepted_in_order(self) -> None:
        """F2: one merge brings two main-side releases and both must be accepted.

        The work branch forks before either tag; main then cuts alpha.1 and
        alpha.2, and the fork merges main once. Both tags are second-parent
        ancestors and arrive at the same position, so the gate has to order the
        pair by ancestry and give each release its own window.
        """
        fx = self.fx
        fx.git("checkout", "-q", "-b", "work")
        fx.change("src/work.txt")
        fx.git("checkout", "-q", "main")
        fx.change("src/one.txt")
        fx.note(1, "Add the first substantive fixture change and its release note.")
        fx.tag("v0.1.0-alpha.1")
        fx.change("src/two.txt")
        fx.note(2, "Add the second substantive fixture change on the main line.")
        fx.tag("v0.1.0-alpha.2")
        fx.git("checkout", "-q", "work")
        fx.git("merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
        arrival = self.arrivals(fx)
        self.assertEqual(arrival["v0.1.0-alpha.1"], arrival["v0.1.0-alpha.2"],
                         "the fixture must collapse both releases onto one arrival")
        proc = fx.run()
        self.assertPass(proc)
        self.assertIn("latest=v0.1.0-alpha.2", proc.stdout)

    def test_one_merge_brought_pair_in_the_wrong_order_is_refused(self) -> None:
        """A shared arrival is still ordered by ancestry, not by tag number."""
        fx = self.fx
        fx.git("checkout", "-q", "-b", "work")
        fx.change("src/work.txt")
        fx.git("checkout", "-q", "main")
        fx.change("src/one.txt")
        fx.note(2, "Add the second substantive fixture change on the main line.")
        fx.tag("v0.1.0-alpha.2")
        fx.change("src/two.txt")
        fx.note(1, "Add the first substantive fixture change and its release note.")
        fx.tag("v0.1.0-alpha.1")
        fx.git("checkout", "-q", "work")
        fx.git("merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
        self.assertEqual(len(set(self.arrivals(fx).values())), 1)
        self.assertFail(fx.run(), "is out of order")


class TestBootstrapAndCandidate(GateCase):
    def test_bootstrap_count_and_candidate(self) -> None:
        self.fx.change("src/one.txt")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("count=1", proc.stdout)
        self.assertIn("latest=none", proc.stdout)
        self.assertIn("next=v0.1.0-alpha.1", proc.stdout)
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.assertFail(self.fx.run(), "before any alpha tag")
        candidate = self.fx.run("--candidate", "v0.1.0-alpha.1")
        self.assertPass(candidate)
        self.assertIn("candidate=v0.1.0-alpha.1", candidate.stdout)

    def test_candidate_needs_substantive_change(self) -> None:
        self.fx.note(1, "Only a release note exists in this window.")
        self.assertFail(self.fx.run("--candidate", "v0.1.0-alpha.1"), "substantive")

    def test_default_rejects_stray_heading_before_first_tag(self) -> None:
        self.fx.note(1, "Add a release note before any tag exists.")
        self.assertFail(self.fx.run(), "before any alpha tag")

    def test_candidate_is_read_only(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        before = {
            "refs": self.fx.git("for-each-ref").stdout,
            "status": self.fx.git("status", "--porcelain").stdout,
            "head": self.fx.rev(),
        }
        hashes = {
            name: hashlib.sha256((self.fx.root / name).read_bytes()).hexdigest()
            for name in ("README.md", "Cargo.toml")
        }
        self.assertPass(self.fx.run("--candidate", "v0.1.0-alpha.1"))
        self.assertEqual(self.fx.git("for-each-ref").stdout, before["refs"])
        self.assertEqual(self.fx.git("status", "--porcelain").stdout, before["status"])
        self.assertEqual(self.fx.rev(), before["head"])
        for name, digest in hashes.items():
            self.assertEqual(
                hashlib.sha256((self.fx.root / name).read_bytes()).hexdigest(), digest
            )


class TestHistoryPreconditions(GateCase):
    def test_dirty_worktree_and_index(self) -> None:
        self.fx.change("src/one.txt")
        (self.fx.root / "README.md").write_text("# changed\n", encoding="utf-8")
        self.assertFail(self.fx.run(), "tracked files are modified", "README.md")
        self.fx.git("checkout", "--", "README.md")
        self.assertPass(self.fx.run())
        self.fx.write("src/one.txt", "staged\n")
        self.fx.git("add", "src/one.txt")
        self.assertFail(self.fx.run(), "tracked files are modified", "src/one.txt")

    def test_shallow_repository(self) -> None:
        self.fx.change("src/one.txt")
        clone = self.tmp / "shallow"
        subprocess.run(
            ["git", "clone", "-q", "--depth", "1", f"file://{self.fx.root}", str(clone)],
            env=self.fx.env,
            check=True,
        )
        install_files(clone, self.fx.base, '{"max_changes": 5}', STUB_OK)
        proc = subprocess.run(
            [sys.executable, "-B", "scripts/check-release.py"],
            cwd=str(clone),
            env=self.fx.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("shallow", proc.stdout + proc.stderr)

    def test_missing_base(self) -> None:
        self.fx.install(base="0" * 40)
        self.assertFail(self.fx.run(), "is missing")

    def test_merge_counts_once(self) -> None:
        self.fx.git("checkout", "-q", "-b", "side")
        self.fx.change("src/side.txt")
        self.fx.git("checkout", "-q", "main")
        self.fx.git("merge", "-q", "--no-ff", "side", "-m", "merge side")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("count=1", proc.stdout)

    def test_cargo_version_stays(self) -> None:
        self.fx.write("Cargo.toml", '[package]\nname = "fixture"\nversion = "0.2.0"\n')
        self.fx.commit("bump", "Cargo.toml")
        self.assertFail(self.fx.run(), "must stay 0.1.0")


class TestCountingAndLimits(GateCase):
    def test_log_only_and_empty_exclusions(self) -> None:
        self.fx.install(policy='{"max_changes": 1}')
        self.fx.write("docs/qa/automated-runs/run.log", "log\n")
        self.fx.commit("log", "docs/qa/automated-runs/run.log")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("count=0", proc.stdout)
        self.fx.empty("empty")
        self.assertIn("count=0", self.fx.run().stdout)
        self.fx.write("src/mixed.txt", "code\n")
        self.fx.write("docs/qa/automated-runs/run2.log", "log\n")
        self.fx.commit("mixed", "src/mixed.txt", "docs/qa/automated-runs/run2.log")
        self.assertFail(self.fx.run(), "count=1", "limit=1")

    def test_threshold_refused_in_default_and_candidate_modes(self) -> None:
        # spec: alpha-rel-03
        self.fx.install(policy='{"max_changes": 2}')
        self.fx.change("src/one.txt")
        self.fx.change("src/two.txt")
        self.assertFail(self.fx.run(), "count=2", "limit=2", "cadence overrun",
                        "create v0.1.0-alpha.1")
        self.fx.note(1, "Ship the first two substantive fixture changes together.")
        candidate = self.fx.run("--candidate", "v0.1.0-alpha.1")
        self.assertFail(candidate, "count=2", "limit=2", "cadence overrun",
                        "recover with v0.1.0-alpha.1")
        self.assertNotIn("WARNING", candidate.stdout + candidate.stderr)

    def test_release_below_limit_passes_and_reports_remaining_budget(self) -> None:
        self.fx.install(policy='{"max_changes": 3}')
        self.fx.change("src/one.txt")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("remaining=2", proc.stdout)
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        candidate = self.fx.run("--candidate", "v0.1.0-alpha.1")
        self.assertPass(candidate)
        self.assertIn("remaining=2", candidate.stdout)
        # The spec scenario requires at least one validated release to exist.
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.change("src/three.txt")
        tagged = self.fx.run()
        self.assertPass(tagged)
        self.assertIn("latest=v0.1.0-alpha.1", tagged.stdout)
        self.assertIn("remaining=1", tagged.stdout)
        self.fx.note(2, "Add two more substantive fixture changes and their release note.")
        candidate2 = self.fx.run("--candidate", "v0.1.0-alpha.2")
        self.assertPass(candidate2)
        self.assertIn("latest=v0.1.0-alpha.1", candidate2.stdout)
        self.assertIn("remaining=1", candidate2.stdout)

    def test_after_tag_window_limit_fails(self) -> None:
        self.fx.install(policy='{"max_changes": 2}')
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.assertPass(self.fx.run())
        self.fx.change("src/two.txt")
        self.fx.change("src/three.txt")
        self.assertFail(self.fx.run(), "count=2", "limit=2", "cadence overrun")

    def test_candidate_audits_prior_releases(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "v0.1.0-alpha.1")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.note(2, "Add the second substantive fixture change for a new window.")
        self.assertFail(
            self.fx.run("--candidate", "v0.1.0-alpha.2"), "v0.1.0-alpha.1"
        )

    def test_over_limit_candidate_is_refused(self) -> None:
        self.fx.install(policy='{"max_changes": 2}')
        for name in ("one", "two", "three"):
            self.fx.change(f"src/{name}.txt")
        self.fx.note(1, "Recover the delayed first alpha release after three changes.")
        proc = self.fx.run("--candidate", "v0.1.0-alpha.1")
        self.assertFail(proc, "count=3", "limit=2", "cadence overrun",
                        "recover with v0.1.0-alpha.1")
        self.assertNotIn("WARNING", proc.stdout + proc.stderr)

    def test_closed_window_over_limit_is_recorded_not_passed(self) -> None:
        self.fx.install(policy='{"max_changes": 2}')
        for name in ("one", "two", "three"):
            self.fx.change(f"src/{name}.txt")
        self.fx.note(1, "Recover the delayed first alpha release after three changes.")
        self.fx.tag("v0.1.0-alpha.1")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("recovered an overrun", proc.stdout)
        self.assertIn("window count=3", proc.stdout)
        self.assertIn("limit=2", proc.stdout)
        self.fx.change("src/four.txt")
        self.fx.change("src/five.txt")
        self.assertFail(self.fx.run(), "count=2", "limit=2", "cadence overrun")

    def test_closed_window_at_limit_is_not_recovered(self) -> None:
        # spec: alpha-rel-03
        self.fx.install(policy='{"max_changes": 2}')
        self.fx.change("src/one.txt")
        self.fx.change("src/two.txt")
        self.fx.note(1, "Ship the first two substantive fixture changes together.")
        self.fx.tag("v0.1.0-alpha.1")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("latest=v0.1.0-alpha.1", proc.stdout)
        self.assertNotIn("recovered an overrun", proc.stdout)

    def test_trailing_blank_readme_edit_counts(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.write("README.md", "# Fixture\n\nNo release yet.\n\n\n")
        self.fx.commit("trailing blanks", "README.md")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("count=2", proc.stdout)

    def test_appended_note_with_blank_separator_is_free(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.1",
            changed="Add the first substantive fixture change and its release note.",
            verify=VERIFY))
        self.fx.commit("note 1", "README.md")
        proc = self.fx.run("--candidate", "v0.1.0-alpha.1")
        self.assertPass(proc)
        self.assertIn("count=1", proc.stdout)

    def test_repeated_cycles_and_note_mismatch(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.assertPass(self.fx.run())
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.1", changed="A rewritten note that drifts from the tag.",
            verify=VERIFY))
        self.fx.commit("drift", "README.md")
        self.assertFail(self.fx.run(), "no longer matches")
        self.fx.change("src/two.txt")
        self.fx.note(2, "Add the second substantive fixture change for a new window.")
        self.assertPass(self.fx.run("--candidate", "v0.1.0-alpha.2"))
        self.fx.tag("v0.1.0-alpha.2", annotated=True)
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("latest=v0.1.0-alpha.2", proc.stdout)
        self.assertIn("count=0", proc.stdout)


class TestReadmeValidation(GateCase):
    def test_version_only_placeholder_and_hidden_fields(self) -> None:
        cases = {
            "version": ("v0.1.0-alpha.1", "version"),
            "backtick": ("`TODO`", "trivial"),
            "comment": ("<!-- placeholder -->", "hidden"),
            "comment_words": ("<!-- updated the hidden loader -->", "hidden"),
            "bump_template": ("Bump version 0.1.0-alpha.12", "version"),
            "punct_version": ("...v0.1.0-alpha.1...", "version"),
        }
        for name, (changed, expected) in cases.items():
            with self.subTest(name=name):
                fx = self.fresh()
                fx.change("src/one.txt")
                fx.note(1, changed)
                self.assertFail(
                    fx.run("--candidate", "v0.1.0-alpha.1"), expected
                )

    def test_missing_blank_between_note_fields_fails(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.write("README.md", "# Fixture\n\nNo release yet.\n\n"
                      "## Latest alpha: v0.1.0-alpha.1\n"
                      "Changed: Add the first substantive fixture change.\n"
                      "Verify: python3 -B tests/test_release.py passes.\n")
        self.fx.commit("note without blank line", "README.md")
        self.assertFail(self.fx.run("--candidate", "v0.1.0-alpha.1"), "blank line between them")

    def test_fake_heading_in_code_fence_is_ignored(self) -> None:
        fx = self.fresh()
        fx.change("src/one.txt")
        fx.write("README.md", "# Fixture\n\n```\n## Latest alpha: v0.1.0-alpha.1\n"
                 "Changed: Fake release note hidden in code.\nVerify: none.\n```\n")
        fx.commit("fake", "README.md")
        self.assertFail(fx.run("--candidate", "v0.1.0-alpha.1"), "missing")

    def test_note_introduced_before_the_tag_passes(self) -> None:
        """The real landing shape: record, then a review note, then the tag.

        FAIL-RELEASE-NOTE-AT-TAG: the record was written at an earlier commit of
        the same landing and the tag named the landed tip, so the block at the
        tag equalled the block at its first parent. The record is fresh in the
        window and is carried at the tag, which is the whole requirement.
        """
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.note(2, "Add the second substantive fixture change for a new window.")
        record = self.fx.rev()
        self.fx.change("docs/review.txt")
        self.fx.empty("tag holder")
        self.fx.tag("v0.1.0-alpha.2")
        self.assertNotEqual(record, self.fx.rev(), "the tag must sit after the record")
        proc = self.fx.run()
        self.assertPass(proc)
        self.assertIn("latest=v0.1.0-alpha.2", proc.stdout)

    def test_tag_only_release_with_an_inherited_note_is_refused(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.empty("tag holder")
        self.fx.tag("v0.1.0-alpha.2")
        self.assertFail(self.fx.run(), "release v0.1.0-alpha.2 README",
                        "expected '## Latest alpha: v0.1.0-alpha.2'")

    def test_changed_copied_from_the_replaced_block_is_refused(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Update the loader cache path for the first release.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.note(2, "Update the loader cache path for the first release.")
        self.fx.tag("v0.1.0-alpha.2")
        self.assertFail(self.fx.run(), "reuses")

    def test_note_only_tag_is_not_a_release(self) -> None:
        self.fx.note(1, "Only a release note exists in this window.")
        self.fx.tag("v0.1.0-alpha.1")
        self.assertFail(self.fx.run(), "no substantive change")

    def test_cosmetic_variant_counts_as_reuse(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Update the loader cache path.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.note(2, "Update the loader cache path!")
        self.assertFail(self.fx.run("--candidate", "v0.1.0-alpha.2"),
                        "reuses an earlier release")

    def test_missing_head_readme_fails(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.git("rm", "-q", "README.md")
        self.fx.commit("drop readme")
        self.assertFail(self.fx.run("--candidate", "v0.1.0-alpha.1"),
                        "README.md is missing")

    def test_default_rejects_accumulated_release_sections(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.1",
            changed="Add the first substantive fixture change and its release note.",
            verify=VERIFY) + "\n## v0.1.0-alpha.1\n\nOld release details.\n")
        self.fx.commit("accumulate old release section", "README.md")
        self.assertFail(self.fx.run(), "accumulated per-release history",
                        "v0.1.0-alpha.1 at line")

    def test_candidate_rejects_accumulated_release_sections(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.2",
            changed="Add the second substantive fixture change and prune old history.",
            verify=VERIFY) + "\n## Release history\n\nSee immutable tags.\n\n"
                      "## v0.1.0-alpha.1\n\nOld release details.\n")
        self.fx.commit("candidate with old release section", "README.md")
        self.assertFail(self.fx.run("--candidate", "v0.1.0-alpha.2"),
                        "accumulated per-release history", "v0.1.0-alpha.1 at line")

    def test_latest_only_layout_and_history_pointer_pass(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.2",
            changed="Add the second substantive fixture change and latest-only history.",
            verify=VERIFY) + "\n## Release history\n\nOlder records live at immutable tags.\n")
        self.fx.commit("latest-only candidate", "README.md")
        self.assertPass(self.fx.run("--candidate", "v0.1.0-alpha.2"))
        self.fx.tag("v0.1.0-alpha.2")
        self.assertPass(self.fx.run())

    def test_fenced_and_commented_legacy_headings_are_ignored(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.1",
            changed="Add the first substantive fixture change and its release note.",
            verify=VERIFY) + "\n## Release history\n\n```markdown\n"
                      "## v0.1.0-alpha.9\n```\n\n<!--\n## v0.1.0-alpha.8\n-->\n")
        self.fx.commit("legacy heading examples", "README.md")
        self.assertPass(self.fx.run("--candidate", "v0.1.0-alpha.1"))
        self.fx.tag("v0.1.0-alpha.1")
        self.assertPass(self.fx.run())

    def test_historical_tag_with_legacy_sections_allows_clean_candidate(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.1",
            changed="Add the first substantive fixture change and its release note.",
            verify=VERIFY) + "\n## v0.1.0-alpha.1\n\nHistorical details stay immutable.\n")
        self.fx.commit("historical layout", "README.md")
        self.fx.tag("v0.1.0-alpha.1")
        self.fx.change("src/two.txt")
        self.fx.write("README.md", NOTE.format(
            tag="v0.1.0-alpha.2",
            changed="Add the second substantive fixture change and clean current history.",
            verify=VERIFY) + "\n## Release history\n\nOlder records live at immutable tags.\n")
        self.fx.commit("clean current candidate", "README.md")
        self.assertPass(self.fx.run("--candidate", "v0.1.0-alpha.2"))
        tagged = self.fx.git("rev-parse", "v0.1.0-alpha.1^{commit}")
        self.fx.tag("v0.1.0-alpha.2")
        self.assertPass(self.fx.run())
        self.assertEqual(self.fx.git("rev-parse", "v0.1.0-alpha.1^{commit}").stdout,
                         tagged.stdout)


class TestTagsAndCandidates(GateCase):
    def test_annotated_tag_passes(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1", annotated=True)
        self.assertPass(self.fx.run())

    def test_bad_tag_names_rejected(self) -> None:
        for name in (
            "v0.1.0-alpha",
            "v0.1.0-alpha.0",
            "v0.1.0-alpha.01",
            "v0.1.0-alpha.x",
                    ):
            with self.subTest(name=name):
                fx = self.fresh()
                fx.change("src/one.txt")
                fx.tag(name)
                self.assertFail(fx.run(), "tag")

    def test_gap_out_of_order_off_line_and_pre_base_tags(self) -> None:
        fx = self.fresh()
        fx.change("src/one.txt")
        fx.tag("v0.1.0-alpha.2")
        self.assertFail(fx.run(), "gap")
        fx = self.fresh()
        fx.change("src/one.txt")
        fx.note(1, "Add the first substantive fixture change and its release note.")
        fx.tag("v0.1.0-alpha.1")
        fx.tag("v0.1.0-alpha.2", annotated=True)
        self.assertFail(fx.run(), "out of order")
        fx = self.fresh()
        fx.git("checkout", "-q", "-b", "side")
        fx.change("src/side.txt")
        fx.tag("v0.1.0-alpha.1")
        fx.git("checkout", "-q", "main")
        self.assertFail(fx.run(), "not on the main line's ancestry")
        fx = self.fresh()
        fx.tag("v0.1.0-alpha.1", annotated=True, rev="HEAD^")
        self.assertFail(fx.run(), "not on the main line's ancestry")

    def test_candidate_sequence_rules(self) -> None:
        self.fx.change("src/one.txt")
        self.fx.note(1, "Add the first substantive fixture change and its release note.")
        self.fx.tag("v0.1.0-alpha.1")
        self.assertFail(
            self.fx.run("--candidate", "v0.1.0-alpha.1"), "out of sequence"
        )
        self.assertFail(
            self.fx.run("--candidate", "v0.1.0-alpha.3"), "out of sequence"
        )
        self.assertFail(
            self.fx.run("--candidate", "v0.1.0-alpha.2"), "no substantive"
        )
        self.assertFail(self.fx.run("--candidate", "0.1.0-alpha.2"), "malformed candidate")


class TestPreventionAndConfig(GateCase):
    def test_prevention_missing_and_nonzero(self) -> None:
        self.fx.install(prevention=None)
        self.assertFail(self.fx.run(), "test_prevention.py is missing")
        self.fx.install(prevention="import sys\nsys.exit(1)\n")
        self.assertFail(self.fx.run(), "prevention test failed")
        self.fx.install(prevention="import sys\nprint('skipped')\nsys.exit(1)\n")
        self.assertFail(self.fx.run(), "prevention test failed")
        self.fx.install(prevention="import sys\nsys.exit(0)\n")
        self.assertFail(self.fx.run(), "without a positive")

    def test_refuses_cross_repo_script(self) -> None:
        other = self.fresh()
        self.fx.change("src/one.txt")
        proc = subprocess.run(
            [sys.executable, "-B", str(self.fx.root / "scripts" / "check-release.py")],
            cwd=str(other.root),
            env=self.fx.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        self.assertIn("another checkout", proc.stdout + proc.stderr)

    def test_policy_validation_and_no_cli_override(self) -> None:
        variants = (
            '{"max_changes": 0}',
            '{"max_changes": -1}',
            '{"max_changes": true}',
            '{"max_changes": 2.5}',
            '{"max_changes": "5"}',
            '{"other": 5}',
            "not json",
        )
        for policy in variants:
            with self.subTest(policy=policy):
                fx = self.fresh()
                fx.install(policy=policy)
                proc = fx.run()
                self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
                self.assertIn("FAIL", proc.stdout + proc.stderr)
        self.fx.install()
        (self.fx.root / "scripts" / "release-policy.json").unlink()
        self.assertEqual(self.fx.run().returncode, 2)
        self.fx.install()
        self.assertEqual(self.fx.run("--limit", "99").returncode, 2)


def load_gate_module():
    """Import the gate by path for the unit seams a fixture repository cannot reach."""
    scripts = str(SOURCE_SCRIPT.parent)
    if scripts not in sys.path:
        sys.path.insert(0, scripts)
    spec = importlib.util.spec_from_file_location("check_release_under_test", SOURCE_SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def readme_note(number: int, changed: str) -> str:
    return NOTE.format(tag=f"v0.1.0-alpha.{number}", changed=changed, verify=VERIFY)


class StubContext:
    """Just enough of the gate's Context for the note-window predicate.

    Positions index a first-parent line of commits; each commit carries one
    README note block. ``at`` re-maps a commit's position, which is how a tag
    brought in by a merge is measured where it arrives instead of where it was
    written. ``index`` keeps the real ancestry order, which is what the window
    between two arrivals is measured in. Nothing here touches Git.
    """

    def __init__(self, blocks: dict, at: dict | None = None) -> None:
        self.ordered = list(blocks)
        self.index = {commit: index for index, commit in enumerate(self.ordered)}
        self.pos = dict(self.index)
        self.pos.update(at or {})
        self.blocks = blocks

    def readme(self, rev: str) -> str:
        return self.blocks[rev]

    def line_position(self, commit: str) -> int:
        return self.pos[commit]

    def ancestor(self, earlier: str, later: str) -> bool:
        return self.index[earlier] <= self.index[later]

    def first_parent(self, commit: str) -> str | None:
        index = self.index[commit]
        return self.ordered[index - 1] if index else None

    def newly_contained(self, floor: str | None, stop: str) -> list:
        start = self.index[floor] + 1 if floor else 0
        return self.ordered[start:self.index[stop] + 1]


class TestReleaseNoteWindow(unittest.TestCase):
    """Pin the freshness predicate where a fixture repository cannot reach it.

    The record must be written inside the window, so a block written before the
    window's start stays refused: here the previous tag arrives by a merge at a
    line position after the commit that wrote the next release's block, which is
    exactly the "inherited from before the window" case.
    """

    def test_block_written_before_the_window_is_refused(self) -> None:
        gate = load_gate_module()
        ctx = StubContext({
            "c0": readme_note(1, "Write the first release record for the window."),
            "c1": readme_note(2, "Write the second release record for the window."),
            "c2": readme_note(2, "Write the second release record for the window."),
            "c3": readme_note(2, "Write the second release record for the window."),
        }, at={"c0": 2})
        tags = [(1, "v0.1.0-alpha.1", "c0"), (2, "v0.1.0-alpha.2", "c3")]
        with self.assertRaises(gate.Gate) as caught:
            gate.audit_releases(ctx, tags)
        message = str(caught.exception)
        self.assertIn("the note is unchanged in this window", message)
        self.assertIn("introduced at c1", message)

    def test_block_written_inside_the_window_is_accepted(self) -> None:
        gate = load_gate_module()
        ctx = StubContext({
            "c0": readme_note(1, "Write the first release record for the window."),
            "c1": readme_note(1, "Write the first release record for the window."),
            "c2": readme_note(2, "Write the second release record for the window."),
            "c3": readme_note(2, "Write the second release record for the window."),
        })
        tags = [(1, "v0.1.0-alpha.1", "c1"), (2, "v0.1.0-alpha.2", "c3")]
        releases = gate.audit_releases(ctx, tags)
        self.assertEqual(["v0.1.0-alpha.1", "v0.1.0-alpha.2"],
                         [release.tag for release in releases])

    def test_two_releases_sharing_one_arrival_are_accepted_in_order(self) -> None:
        """One merge can bring two releases, and they collapse onto one arrival.

        F2: with the window measured only in line positions the second release's
        window was empty, so a release the contract allows was refused. Each of
        the two now owns the part of the shared arrival the earlier one did not
        already contain.
        """
        gate = load_gate_module()
        ctx = StubContext({
            "c0": "# Fixture\n\nNo release yet.\n",
            "c1": readme_note(1, "Write the first release record for the window."),
            "c2": readme_note(2, "Write the second release record for the window."),
        }, at={"c1": 2, "c2": 2})
        tags = [(1, "v0.1.0-alpha.1", "c1"), (2, "v0.1.0-alpha.2", "c2")]
        releases = gate.audit_releases(ctx, tags)
        self.assertEqual([2, 2], [release.pos for release in releases])
        self.assertEqual(["v0.1.0-alpha.1", "v0.1.0-alpha.2"],
                         [release.tag for release in releases])

    def test_shared_arrival_in_the_wrong_order_is_refused(self) -> None:
        """The tie-break is ancestry: the earlier tag must come first in it."""
        gate = load_gate_module()
        ctx = StubContext({
            "c0": "# Fixture\n\nNo release yet.\n",
            "c1": readme_note(2, "Write the second release record for the window."),
            "c2": readme_note(1, "Write the first release record for the window."),
        }, at={"c1": 2, "c2": 2})
        tags = [(1, "v0.1.0-alpha.1", "c2"), (2, "v0.1.0-alpha.2", "c1")]
        with self.assertRaises(gate.Gate) as caught:
            gate.audit_releases(ctx, tags)
        self.assertIn("is out of order", str(caught.exception))


if __name__ == "__main__":
    unittest.main()
