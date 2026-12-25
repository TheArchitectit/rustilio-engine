#!/usr/bin/env python3
"""Offline redaction regressions: failures must not disclose local detail."""
import unittest

from test_nvdriver_sync import RepoTest, nv

PRIVATE = "TOP-SECRET-LOCAL-NAME"


class RedactionTests(RepoTest):
    # spec: drv-lane-07
    def test_dirty_failure_reports_no_path_or_filename(self):
        note = self.source / PRIVATE
        note.write_text("mine\n")
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("not clean", out)
        self.assertNotIn(PRIVATE, out)
        self.assertNotIn(str(self.source), out)
        self.assertNotIn(str(self.base), out)

    def test_ignored_dirty_failure_reports_no_filename(self):
        (self.source / (PRIVATE + ".log")).write_text("ignored\n")
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertNotIn(PRIVATE, out)
        self.assertNotIn(str(self.source), out)

    def test_bad_source_failure_reports_no_path(self):
        missing = self.base / PRIVATE
        code, out, _ = self.run_check(source=missing)
        self.assertEqual(1, code, out)
        self.assertIn("not a directory", out)
        self.assertNotIn(PRIVATE, out)
        self.assertNotIn(str(self.base), out)

    def test_in_progress_failure_reports_no_path(self):
        self.write(self.source / ".git" / "MERGE_HEAD", self.B + "\n")
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("in-progress", out)
        self.assertNotIn(str(self.source), out)

    def test_case_variant_remote_alongside_origin_fails_without_echo(self):
        self.git(["-C", str(self.source), "config", "remote.Origin.url", nv.CANONICAL_URL])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertNotIn(str(self.source), out)
        self.assertNotIn(str(self.base), out)

    def test_only_case_variant_remote_fails_without_echo(self):
        self.git(["-C", str(self.source), "remote", "remove", "origin"])
        self.git(["-C", str(self.source), "config", "remote.Origin.url", nv.CANONICAL_URL])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertNotIn(str(self.source), out)

    def test_hostile_branch_bytes_are_not_echoed(self):
        for output in (f"ref: refs/tags/{PRIVATE}\tHEAD\n{'b' * 40}\tHEAD\n",
                       f"ref: refs/heads/bad branch {PRIVATE}\tHEAD\n{'b' * 40}\tHEAD\n"):
            with self.assertRaises(nv.Stop) as caught:
                nv.parse_remote(output)
            self.assertEqual(nv.FAIL, caught.exception.code)
            self.assertNotIn(PRIVATE, caught.exception.message)


if __name__ == "__main__":
    unittest.main()
