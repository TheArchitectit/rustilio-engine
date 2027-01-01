# completion audit wiring (2027-01-01): requirements this file proves.
# spec: alpha-release-discipline-01, alpha-release-discipline-21
#   alpha-release-discipline-01 - row shape, unique failure id and the bound regression disproof rules
#   alpha-release-discipline-21 - edited registry history fails the gate

#!/usr/bin/env python3
"""Negative tests for the prevention gate, on isolated synthetic fixtures only.

No test here runs the real gate or touches the real registry: every gate call
targets a throwaway temp Git repository. The required negatives are a real
failing synthetic reactivation, a skipped named test, a missing named test and
an edited registry history; malformed rows, a non-ancestor fix_commit and a
vacuous pattern are covered too. Dispatched-trigger cases live in the named tests.
"""
from __future__ import annotations

import importlib.util
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
_SPEC = importlib.util.spec_from_file_location(
    "prevention_gate", ROOT / "tests" / "test_prevention.py")
prevention = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(prevention)

SPEC_REL = "openspec/fixture-spec.md"


def _env():
    env = dict(os.environ)
    env.update({
        "GIT_AUTHOR_NAME": "fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
        "GIT_COMMITTER_NAME": "fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
        "GIT_CONFIG_NOSYSTEM": "1",
    })
    return env


def _git(repo, *args):
    result = subprocess.run(
        ["git", "-C", str(repo), "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
        capture_output=True, env=_env())
    if result.returncode != 0:
        raise AssertionError(f"git {args} failed: {result.stderr.decode('utf-8', 'replace')}")
    return result


def _row(regression_test, fix_commit, failure_id="FAIL-fixture1"):
    return {
        "failure_id": failure_id,
        "timestamp": "2026-12-25T04:27:24Z",
        "category": "config",
        "severity": "high",
        "error_message": "fixture failure",
        "root_cause": "fixture root cause",
        "affected_files": [".github/workflows/cuda-nvdriver.yml"],
        "fix_commit": fix_commit,
        "regression_pattern": "(?i)nvdriver",
        "prevention_rule": "prevent reactivation only; underlying defects remain open",
        "status": "resolved",
        "evidence": "fixture evidence",
        "spec_path": SPEC_REL,
        "regression_test": regression_test,
    }


class Repo:
    """One throwaway Git repository with a base commit and an empty registry."""

    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="prevention-fixture-"))
        _git(self.dir, "init", "-q", "-b", "main")
        (self.dir / SPEC_REL).parent.mkdir(parents=True, exist_ok=True)
        (self.dir / SPEC_REL).write_text("# fixture spec\n", encoding="utf-8")
        (self.dir / ".guardrails").mkdir()
        self.registry = self.dir / prevention.REGISTRY_REL
        self.registry.write_text("", encoding="utf-8")
        self.commit("base")
        self.base = _git(self.dir, "rev-parse", "HEAD").stdout.decode().strip()

    def row(self, regression_test, failure_id="FAIL-fixture1"):
        """A resolved row whose fix_commit is the real temporary base SHA."""
        return _row(regression_test, self.base, failure_id)

    def write(self, rows):
        self.registry.write_text(
            "".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")

    def write_scrub_map(self, pairs):
        directory = self.dir / "openspec" / "slices"
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "scrub-map-fixture.json").write_text(
            json.dumps({"schema": "devgate.scrub-map/v1", "pairs": pairs}),
            encoding="utf-8")

    def commit(self, message="change"):
        _git(self.dir, "add", "-A")
        _git(self.dir, "commit", "-q", "-m", message)
        return _git(self.dir, "rev-parse", "HEAD").stdout.decode().strip()

    def gate(self, test_cases):
        return prevention.run_gate(self.dir, base=self.base, test_cases=test_cases)

    def cleanup(self):
        shutil.rmtree(self.dir, ignore_errors=True)


class ProcessMigrationTests(unittest.TestCase):
    def test_only_bound_corrections_repair_frozen_prefix(self):
        lines = (ROOT / prevention.REGISTRY_REL).read_bytes().splitlines(keepends=True)
        for sample in (lines[:5], lines[:7], lines + [lines[5]],
                       [*lines[:3], lines[3].replace(b"PROC-09", b"PROC-99"), *lines[4:]],
                       [*lines[:5], lines[5].replace(b"original_sha256", b"unbound"), *lines[6:]],
                       lines + [lines[2]]):
            disk = b"".join(sample)
            rows, parse_errors = prevention.parse_registry(disk.decode())
            self.assertFalse(parse_errors)
            valid, errors = prevention.process_rows(disk, rows)
            self.assertTrue(errors or prevention.validate_rows(valid))


class PassingCase(unittest.TestCase):
    def test_ok(self):
        self.assertTrue(True)


class SkipCase(unittest.TestCase):
    def test_skip(self):
        self.skipTest("fixture skip")


class ExpectedFailureCase(unittest.TestCase):
    @unittest.expectedFailure
    def test_xfail(self):
        self.fail("fixture expected failure")


class ReactivationCase(unittest.TestCase):
    root = None

    def test_no_driver_marked(self):
        self.assertEqual([], prevention.scan_driver_workflows(self.root))


class PreventionGateNegativeTests(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()
        self.addCleanup(self.repo.cleanup)

    def test_passing_append_passes(self):
        self.repo.write([self.repo.row("PassingCase.test_ok")])
        self.repo.commit("append one row")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(0, code, "\n".join(lines))

    def test_fixture_push_reactivation_fails_the_gate(self):
        workflow = self.repo.dir / ".github" / "workflows" / "cuda-nvdriver.yml"
        workflow.parent.mkdir(parents=True)
        workflow.write_text(
            "name: CUDA nvdriver acceptance\non:\n  push:\n"
            "jobs:\n  lane:\n    runs-on: [self-hosted, gpu-nvdriver]\n", encoding="utf-8")
        self.repo.write([self.repo.row("ReactivationCase.test_no_driver_marked")])
        self.repo.commit("reactivate workflow without a dispatch trigger")
        ReactivationCase.root = self.repo.dir
        code, lines = self.repo.gate([ReactivationCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("ReactivationCase.test_no_driver_marked", "\n".join(lines))

    def test_skipped_named_test_fails(self):
        self.repo.write([self.repo.row("SkipCase.test_skip")])
        self.repo.commit("skip row")
        code, lines = self.repo.gate([SkipCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("skipped:", "\n".join(lines))

    def test_missing_named_test_fails(self):
        self.repo.write([self.repo.row("Nope.test_absent")])
        self.repo.commit("missing row")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("unknown regression_test", "\n".join(lines))

    def test_edited_registry_history_fails(self):
        row = self.repo.row("PassingCase.test_ok")
        self.repo.write([row])
        self.repo.commit("append")
        self.repo.write([dict(row, error_message="edited after the fact")])
        self.repo.commit("edit an earlier row")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("history rewritten", "\n".join(lines))

    def test_expected_failure_named_test_fails(self):
        self.repo.write([self.repo.row("ExpectedFailureCase.test_xfail")])
        self.repo.commit("xfail row")
        code, lines = self.repo.gate([ExpectedFailureCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("expected failure is not a pass", "\n".join(lines))

    def test_resolved_fix_commit_must_be_ancestor(self):
        row = self.repo.row("PassingCase.test_ok")
        row["fix_commit"] = "1" * 40
        self.repo.write([row])
        self.repo.commit("unknown fix commit")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("not an ancestor of HEAD", "\n".join(lines))

    def test_displaced_fix_commit_resolves_through_the_successor_map(self):
        # History-reconciliation provision (2027-01-01): a row that names a
        # pre-rewrite commit resolves through the recorded successor map.
        row = self.repo.row("PassingCase.test_ok")
        row["fix_commit"] = "1" * 40
        self.repo.write([row])
        self.repo.write_scrub_map({"1" * 40: self.repo.base})
        self.repo.commit("displaced fix commit with a recorded successor")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(0, code, "\n".join(lines))

    def test_unmapped_displaced_fix_commit_still_fails(self):
        # Negative control: an unmapped commit is never reconciled.
        row = self.repo.row("PassingCase.test_ok")
        row["fix_commit"] = "1" * 40
        self.repo.write([row])
        self.repo.write_scrub_map({"2" * 40: self.repo.base})
        self.repo.commit("displaced fix commit with no recorded successor")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("not an ancestor of HEAD", "\n".join(lines))

    def test_recorded_successor_that_did_not_land_still_fails(self):
        # Negative control: the successor must itself be an ancestor of HEAD.
        row = self.repo.row("PassingCase.test_ok")
        row["fix_commit"] = "1" * 40
        self.repo.write([row])
        self.repo.write_scrub_map({"1" * 40: "2" * 40})
        self.repo.commit("successor recorded but never landed")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("not an ancestor of HEAD", "\n".join(lines))

    def test_fix_commit_rebase_to_recorded_successor_is_reconciled(self):
        # The framework's remedy for an orphaned fix_commit is to re-base the
        # row to the commit on a branch. When the new value is the RECORDED
        # scrub successor of the old one, the edit is the recorded history
        # reconciliation, not a rewritten record.
        row = self.repo.row("PassingCase.test_ok")
        row["fix_commit"] = "1" * 40
        self.repo.write([row])
        self.repo.write_scrub_map({"1" * 40: self.repo.base})
        self.repo.commit("row carries a displaced fix_commit")
        row["fix_commit"] = self.repo.base
        self.repo.write([row])
        self.repo.commit("re-base the row to its recorded successor")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(0, code, "\n".join(lines))

    def test_rebase_to_an_unrecorded_commit_still_fails(self):
        # Negative control: only recorded successors reconcile.
        row = self.repo.row("PassingCase.test_ok")
        row["fix_commit"] = "1" * 40
        self.repo.write([row])
        self.repo.write_scrub_map({"1" * 40: self.repo.base})
        self.repo.commit("row carries a displaced fix_commit")
        row["fix_commit"] = "2" * 40
        self.repo.write([row])
        self.repo.commit("re-base to something no map records")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("registry history rewritten", "\n".join(lines))

    def test_other_field_edits_are_still_history_rewrites(self):
        # Negative control: the provision covers fix_commit re-bases only.
        row = self.repo.row("PassingCase.test_ok")
        self.repo.write([row])
        self.repo.write_scrub_map({})
        self.repo.commit("resolved row")
        row["error_message"] = "silently edited after the fact"
        self.repo.write([row])
        self.repo.commit("edit an earlier field in place")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("registry history rewritten", "\n".join(lines))

    def test_missing_spec_path_fails_the_gate(self):
        row = self.repo.row("PassingCase.test_ok")
        row["spec_path"] = "openspec/does-not-exist.md"
        self.repo.write([row])
        self.repo.commit("missing spec")
        code, lines = self.repo.gate([PassingCase])
        self.assertEqual(1, code, "\n".join(lines))
        self.assertIn("spec_path does not exist", "\n".join(lines))

    def test_zero_tests_guard(self):
        self.assertIn("zero tests executed", prevention.evaluate_result(unittest.TestResult()))

    def test_duplicate_failure_id_rejected(self):
        rows = [(1, self.repo.row("PassingCase.test_ok", "FAIL-dup")),
                (2, self.repo.row("PassingCase.test_ok", "FAIL-dup"))]
        errors = prevention.validate_rows(rows)
        self.assertTrue(any("duplicate failure_id" in error for error in errors), errors)

    def test_malformed_category_fails_closed(self):
        row = self.repo.row("PassingCase.test_ok")
        row["category"] = ["config"]
        errors = prevention.validate_rows([(1, row)])
        self.assertTrue(any("category not one of" in error for error in errors), errors)

    def test_affected_files_must_be_a_list(self):
        row = self.repo.row("PassingCase.test_ok")
        row["affected_files"] = ".github/workflows/cuda-nvdriver.yml"
        errors = prevention.validate_rows([(1, row)])
        self.assertTrue(any("affected_files must be a nonempty list" in e for e in errors), errors)

    def test_blank_spec_path_rejected(self):
        row = self.repo.row("PassingCase.test_ok")
        row["spec_path"] = "   "
        errors = prevention.validate_rows([(1, row)])
        self.assertTrue(any("spec_path must be a nonempty" in error for error in errors), errors)

    def test_vacuous_pattern_rejected(self):
        row = self.repo.row("PassingCase.test_ok")
        row["regression_pattern"] = ".*"
        errors = prevention.validate_rows([(1, row)])
        self.assertTrue(any("vacuous" in error for error in errors), errors)

    def test_comment_line_rejected(self):
        rows, errors = prevention.parse_registry("# a comment\n")
        self.assertEqual([], rows)
        self.assertTrue(any("comments are not allowed" in error for error in errors), errors)


def load_tests(loader, tests, pattern):
    """Run only the negative gate tests; the fixture Case classes are inputs."""
    return loader.loadTestsFromTestCase(PreventionGateNegativeTests)


if __name__ == "__main__":
    unittest.main()
