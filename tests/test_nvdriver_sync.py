#!/usr/bin/env python3
"""Offline tests: synthetic Git clones replace both live transports."""
import contextlib
import importlib.util
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
_SPEC = importlib.util.spec_from_file_location(
    "check_nvdriver", ROOT / "scripts" / "check-nvdriver.py")
nv = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(nv)
MOVED = "c" * 40


def clean_env(home):
    env = {k: v for k, v in os.environ.items()
           if not k.startswith("GIT_") and k not in ("SSH_ASKPASS", "SSH_AUTH_SOCK")}
    env.update(HOME=str(home), GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
               GIT_ATTR_NOSYSTEM="1", GIT_TERMINAL_PROMPT="0", LC_ALL="C")
    return env

class RepoTest(unittest.TestCase):
    """A bare upstream with commits A and B, and a checkout parked at A."""
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.home = self.base / "home"
        self.home.mkdir()
        self.upstream = self.base / "upstream.git"
        self.seed = self.base / "seed"
        self.git(["init", "-q", "-b", "main", str(self.seed)])
        self.write(self.seed / "a.txt", "one\n")
        self.write(self.seed / ".gitignore", "*.log\n")
        self.git(["-C", str(self.seed), "add", "."])
        self.git(["-C", str(self.seed), "commit", "-q", "-m", "A"])
        self.A = self.head(self.seed)
        self.write(self.seed / "b.txt", "two\n")
        self.git(["-C", str(self.seed), "add", "."])
        self.git(["-C", str(self.seed), "commit", "-q", "-m", "B"])
        self.B = self.head(self.seed)
        self.git(["init", "-q", "--bare", "-b", "main", str(self.upstream)])
        self.git(["-C", str(self.seed), "remote", "add", "origin", str(self.upstream)])
        self.git(["-C", str(self.seed), "push", "-q", "origin", "main"])
        self.source = self.base / "nvdriver"
        self.git(["clone", "-q", str(self.upstream), str(self.source)])
        self.git(["-C", str(self.source), "checkout", "-q", "-B", "main", self.A])
        self.git(["-C", str(self.source), "remote", "set-url", "origin", nv.CANONICAL_URL])
        self.fetch_calls = []

    def git(self, args, cwd=None):
        return subprocess.run(
            ["git", "-c", "user.email=test@example.invalid", "-c", "user.name=test",
             "-c", "core.hooksPath=" + os.devnull, *args],
            cwd=str(cwd or self.base), env=clean_env(self.home),
            capture_output=True, text=True, check=True)

    def write(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def head(self, repo=None):
        return self.git(["-C", str(repo or self.source), "rev-parse", "HEAD"]).stdout.strip()

    def tracking(self, branch="main"):
        ref = f"refs/remotes/origin/{branch}"
        return self.git(["-C", str(self.source), "rev-parse", ref]).stdout.strip()

    def set_tracking(self, oid):
        self.git(["-C", str(self.source), "update-ref", "refs/remotes/origin/main", oid])

    def has_object(self, rev):
        cp = subprocess.run(["git", "-C", str(self.source), "cat-file", "-e", rev + "^{commit}"],
                            env=clean_env(self.home), capture_output=True, text=True)
        return cp.returncode == 0

    def checkout(self, commit):
        self.git(["-C", str(self.source), "checkout", "-q", "-B", "main", commit])

    def advance_upstream(self, name="c.txt", text="three\n"):
        self.write(self.seed / name, text)
        self.git(["-C", str(self.seed), "add", "."])
        self.git(["-C", str(self.seed), "commit", "-q", "-m", "C"])
        self.git(["-C", str(self.seed), "push", "-q", "origin", "main"])
        return self.head(self.seed)

    def remote(self, *identities):
        queue = list(identities)
        calls = []
        def query(timeout=nv.TIMEOUT):
            if not queue:
                raise AssertionError("unexpected extra upstream query")
            value = queue.pop(0)
            calls.append(value)
            return value
        query.calls = calls
        return query

    def local_fetch(self, scratch, branch, timeout=nv.TIMEOUT):
        self.fetch_calls.append(branch)
        self.git(["-C", str(scratch), "-c", "protocol.allow=never",
                  "-c", "protocol.file.allow=always", "fetch", "-q", "--no-tags",
                  "--no-prune", "--no-write-fetch-head", str(self.upstream),
                  f"refs/heads/{branch}:refs/nvdriver/upstream"])
        return self.git(["-C", str(scratch), "rev-parse",
                         "refs/nvdriver/upstream"]).stdout.strip()

    def run_check(self, *args, remote=None, fetch=None, transfer=None, source=None):
        query = remote if remote is not None else self.remote(("main", self.B),
                                                              ("main", self.B))
        fetch = fetch if fetch is not None else self.local_fetch
        old_query, old_fetch, old_transfer = nv.remote_head, nv.fetch_upstream, nv.transfer_objects
        nv.remote_head, nv.fetch_upstream = query, fetch
        if transfer is not None:
            nv.transfer_objects = transfer
        self.fetch_calls = []
        try:
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
                code = nv.main(["--source", str(source or self.source), *args])
            return code, buf.getvalue(), query
        finally:
            nv.remote_head, nv.fetch_upstream, nv.transfer_objects = (
                old_query, old_fetch, old_transfer)

class RefreshTests(RepoTest):
    def test_fast_forward_updates_content_and_reports_both_shas(self):
        code, out, query = self.run_check()
        self.assertEqual(0, code, out)
        self.assertEqual(self.B, self.head())
        self.assertEqual("two\n", (self.source / "b.txt").read_text())
        self.assertEqual("one\n", (self.source / "a.txt").read_text())
        self.assertIn("main", out)
        self.assertIn(self.B, out)
        self.assertIn("advanced from " + self.A, out)
        self.assertEqual(["main"], self.fetch_calls)
        self.assertEqual(2, len(query.calls))
    def test_up_to_date_needs_no_fetch_and_one_query(self):
        self.checkout(self.B)
        code, out, query = self.run_check()
        self.assertEqual(0, code, out)
        self.assertIn("up to date", out)
        self.assertEqual([], self.fetch_calls)
        self.assertEqual(1, len(query.calls))
    def test_verify_only_passes_in_sync_without_fetching(self):
        self.checkout(self.B)
        code, out, _ = self.run_check("--verify-only")
        self.assertEqual(0, code, out)
        self.assertIn("verified", out)
        self.assertEqual([], self.fetch_calls)
    def test_expect_passes_for_exact_identity(self):
        self.checkout(self.B)
        code, out, _ = self.run_check("--expect", self.B)
        self.assertEqual(0, code, out)
        self.assertIn("matches expected", out)
        self.assertEqual([], self.fetch_calls)

class MissingObjectTests(RepoTest):
    """B is checked out but its successor C is not in the checkout yet."""
    # spec: drv-lane-07
    def test_advances_checkout_and_origin_tracking_to_missing_object(self):
        self.checkout(self.B)
        self.assertEqual(self.B, self.tracking())
        self.git(["-C", str(self.source), "update-ref", "refs/heads/keep", self.A])
        self.git(["-C", str(self.source), "tag", "keeper", self.A])
        moved = self.advance_upstream()
        self.assertNotEqual(self.B, moved)
        self.assertFalse(self.has_object(moved))
        code, out, _ = self.run_check(remote=self.remote(("main", moved), ("main", moved)))
        self.assertEqual(0, code, out)
        self.assertEqual(moved, self.head())
        self.assertEqual(moved, self.tracking())
        self.assertEqual("three\n", (self.source / "c.txt").read_text())
        self.assertEqual(self.A, self.git(["-C", str(self.source), "rev-parse",
                                           "refs/heads/keep"]).stdout.strip())
        self.assertEqual(self.A, self.git(["-C", str(self.source), "rev-parse",
                                           "refs/tags/keeper"]).stdout.strip())
        self.assertEqual(["main"], self.fetch_calls)

class TrackingRefTests(RepoTest):
    def test_missing_tracking_ref_is_created_after_transfer(self):
        self.git(["-C", str(self.source), "update-ref", "-d", "refs/remotes/origin/main"])
        code, out, _ = self.run_check()
        self.assertEqual(0, code, out)
        self.assertEqual(self.B, self.tracking())
        self.assertEqual(self.B, self.head())
    def test_diverged_tracking_ref_and_checkout_are_unchanged(self):
        self.git(["-C", str(self.source), "commit", "-q", "--allow-empty", "-m", "local"])
        diverged = self.head()
        self.set_tracking(diverged)
        self.checkout(self.A)
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("rewind or diverge", out)
        self.assertEqual(diverged, self.tracking())
        self.assertEqual(self.A, self.head())
        self.assertFalse((self.source / "b.txt").exists())
    def test_tracking_ref_cannot_rewind(self):
        ahead = self.advance_upstream()
        self.git(["-C", str(self.source), "fetch", str(self.upstream),
                  "refs/heads/main:refs/remotes/origin/main"])
        self.git(["-C", str(self.upstream), "update-ref", "refs/heads/main", self.B])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("rewind or diverge", out)
        self.assertEqual(ahead, self.tracking())
        self.assertEqual(self.A, self.head())
    def test_symbolic_tracking_ref_is_not_written_through(self):
        self.git(["-C", str(self.source), "symbolic-ref",
                  "refs/remotes/origin/main", "refs/heads/main"])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("symbolic", out)
        self.assertEqual("refs/heads/main", self.git(
            ["-C", str(self.source), "symbolic-ref", "refs/remotes/origin/main"]).stdout.strip())
        self.assertEqual(self.A, self.head())
        self.assertFalse((self.source / "b.txt").exists())
    def test_concurrent_tracking_update_wins_compare_and_swap_race(self):
        self.set_tracking(self.A)
        competing = self.advance_upstream()
        self.git(["-C", str(self.source), "fetch", str(self.upstream), "refs/heads/main"])
        self.git(["-C", str(self.upstream), "update-ref", "refs/heads/main", self.B])
        real = nv._git
        raced = []
        def concurrent(args, cwd, **kwargs):
            if args[0] == "update-ref" and not raced:
                raced.append(True)
                self.set_tracking(competing)
            return real(args, cwd, **kwargs)
        nv._git = concurrent
        try:
            code, out, _ = self.run_check()
        finally:
            nv._git = real
        self.assertEqual(1, code, out)
        self.assertIn("changed concurrently", out)
        self.assertEqual(competing, self.tracking())
        self.assertEqual(self.A, self.head())
    def test_transfer_uses_no_destination_fetch_and_guarded_no_deref_update(self):
        real = nv._git
        calls = []
        def observe(args, cwd, **kwargs):
            calls.append(list(args))
            return real(args, cwd, **kwargs)
        nv._git = observe
        try:
            code, out, _ = self.run_check()
        finally:
            nv._git = real
        self.assertEqual(0, code, out)
        transfer = next(args for args in calls if args[0] == "fetch"
                        and args[-1] == "refs/nvdriver/upstream")
        self.assertNotIn(":", transfer[-1])
        update = next(args for args in calls if args[0] == "update-ref")
        self.assertEqual(["update-ref", "--no-deref", "refs/remotes/origin/main",
                          self.B, self.B], update)

class RaceTests(RepoTest):
    """The transfer must not be trusted blindly for the fast-forward."""
    # spec: drv-lane-07
    def test_branch_change_during_transfer_fails_before_fast_forward(self):
        real = nv.transfer_objects
        def racing(source, scratch, branch):
            real(source, scratch, branch)
            self.git(["-C", str(source), "checkout", "-q", "-B", "other"])
        code, out, _ = self.run_check(transfer=racing)
        self.assertEqual(1, code, out)
        self.assertIn("checked out", out)
        self.assertEqual("other", self.git(["-C", str(self.source), "symbolic-ref",
                                            "--short", "HEAD"]).stdout.strip())
        self.assertEqual(self.A, self.head())
        self.assertFalse((self.source / "b.txt").exists())
    def test_dirty_tracked_file_during_transfer_fails_before_fast_forward(self):
        real = nv.transfer_objects
        def racing(source, scratch, branch):
            real(source, scratch, branch)
            self.write(Path(source) / "a.txt", "changed\n")
        code, out, _ = self.run_check(transfer=racing)
        self.assertEqual(1, code, out)
        self.assertIn("not clean", out)
        self.assertEqual(self.A, self.head())
        self.assertEqual("changed\n", (self.source / "a.txt").read_text())

class OutputTests(RepoTest):
    # spec: drv-lane-07
    def test_pass_line_reports_identity_without_local_path(self):
        code, out, _ = self.run_check()
        self.assertEqual(0, code, out)
        line = next(ln for ln in out.splitlines() if ln.startswith("PASS"))
        self.assertTrue(line.startswith("PASS nvdriver main " + self.B), line)
        self.assertNotIn(str(self.source), out)
        self.assertNotIn(str(self.base), out)
    def test_fail_does_not_echo_configured_url_with_credentials(self):
        secret = "https://user:s3cr3t-token@example.invalid/nvdriver.git"
        self.git(["-C", str(self.source), "remote", "set-url", "origin", secret])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("canonical URL", out)
        self.assertNotIn("s3cr3t-token", out)
        self.assertNotIn("example.invalid", out)
    def test_dangerous_config_key_credentials_and_paths_are_redacted(self):
        key = "url.https://user:s3cr3t@private.invalid/team/private/path/.insteadOf"
        self.git(["-C", str(self.source), "config", key, nv.CANONICAL_URL])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("unsafe local git config", out)
        for secret in ("s3cr3t", "private.invalid", "private/path", "url."):
            self.assertNotIn(secret, out)
    def test_config_git_stderr_and_include_filename_are_redacted(self):
        included = self.base / "private-config-location.cfg"
        self.write(included, "bad line PRIVATE-STDERR-MARKER\n")
        self.git(["-C", str(self.source), "config", "include.path", str(included)])
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("git rev-parse failed", out)
        self.assertNotIn("PRIVATE-STDERR-MARKER", out)
        self.assertNotIn(str(included), out)
        self.assertNotIn(str(self.base), out)
    def test_expect_head_failure_reports_no_local_path(self):
        with self.assertRaises(nv.Stop) as caught:
            nv.preflight(self.source, "main", expect_head="d" * 40)
        self.assertIn("HEAD moved", caught.exception.message)
        self.assertNotIn(str(self.source), caught.exception.message)

class EnvironmentTests(RepoTest):
    # spec: drv-lane-07
    def test_git_env_is_minimal_with_isolated_home(self):
        env = nv._env(None)
        allowed = {"HOME", "PATH", "LC_ALL", "LANG", "SSH_ASKPASS"}
        for key in env:
            self.assertTrue(key in allowed or key.startswith("GIT_"), key)
        self.assertNotIn("SSH_AUTH_SOCK", env)
        self.assertEqual("1", env["GIT_NO_LAZY_FETCH"])
        self.assertEqual("1", env["GIT_NO_REPLACE_OBJECTS"])
        home = Path(env["HOME"])
        self.assertTrue(home.is_dir())
        self.assertFalse((home / ".netrc").exists())
        self.assertNotEqual(os.path.realpath(Path.home()), os.path.realpath(home))
    def test_ceiling_directory_is_a_real_path(self):
        env = nv._env(self.base / "scratch")
        self.assertEqual(os.path.realpath(self.base / "scratch"),
                         env["GIT_CEILING_DIRECTORIES"])

class VerifyTests(RepoTest):
    def test_verify_only_reports_drift_without_touching_checkout(self):
        code, out, _ = self.run_check("--verify-only")
        self.assertEqual(1, code, out)
        self.assertIn("drifted", out)
        self.assertEqual(self.A, self.head())
        self.assertFalse((self.source / "b.txt").exists())
        self.assertEqual([], self.fetch_calls)
    def test_verify_only_rejects_moved_default_branch(self):
        code, out, _ = self.run_check("--verify-only", remote=self.remote(("trunk", self.B)))
        self.assertEqual(1, code, out)
        self.assertIn("live default", out)
        self.assertEqual(self.A, self.head())
    def test_expect_rejects_checkout_that_already_advanced(self):
        self.checkout(self.B)
        code, out, _ = self.run_check("--expect", self.A)
        self.assertEqual(1, code, out)
        self.assertIn("not expected", out)
        self.assertEqual(self.B, self.head())
        self.assertEqual([], self.fetch_calls)
    def test_expect_rejects_checkout_still_behind(self):
        code, out, _ = self.run_check("--expect", self.B)
        self.assertEqual(1, code, out)
        self.assertIn("drifted", out)
        self.assertEqual(self.A, self.head())
        self.assertEqual([], self.fetch_calls)
    def test_expect_rejects_upstream_that_moved_past_the_expected_sha(self):
        code, out, _ = self.run_check("--expect", self.A, remote=self.remote(("main", self.B)))
        self.assertEqual(1, code, out)
        self.assertIn("live upstream tip", out)
        self.assertEqual(self.A, self.head())
    def test_invalid_expect_fails_before_any_network_query(self):
        def unexpected(timeout=nv.TIMEOUT):
            self.fail("upstream queried despite an invalid --expect")
        private = str(self.base / "TOP-SECRET-LOCAL-NAME")
        code, out, _ = self.run_check("--expect", private, remote=unexpected)
        self.assertEqual(1, code, out)
        self.assertIn("40 lowercase hex", out)
        self.assertNotIn(private, out)
        self.assertNotIn(str(self.base), out)

class MidRunTests(RepoTest):
    def test_upstream_advance_between_query_and_fetch_fails_closed(self):
        moved = self.advance_upstream()
        code, out, _ = self.run_check(remote=self.remote(("main", self.B)))
        self.assertEqual(1, code, out)
        self.assertIn("changed mid-run", out)
        self.assertEqual(self.A, self.head())
        self.assertFalse((self.source / "c.txt").exists())
        self.assertNotEqual(self.B, moved)
    def test_upstream_advance_after_sync_is_reported(self):
        code, out, query = self.run_check(
            remote=self.remote(("main", self.B), ("main", MOVED)))
        self.assertEqual(1, code, out)
        self.assertIn("changed mid-run", out)
        self.assertEqual(self.B, self.head())
        self.assertEqual(2, len(query.calls))
    def test_post_sync_network_failure_is_not_run_after_advance(self):
        calls = []
        def flaky(timeout=nv.TIMEOUT):
            calls.append(1)
            if len(calls) == 1:
                return ("main", self.B)
            raise nv.Stop(nv.NOT_RUN, "network unavailable")
        code, out, _ = self.run_check(remote=flaky)
        self.assertEqual(2, code, out)
        self.assertIn("NOT_RUN", out)
        self.assertEqual(self.B, self.head())

class BadSourceTests(RepoTest):
    """Every bad precondition must fail without changing the checkout."""
    def refuse(self, *args, **kwargs):
        code, out, _ = self.run_check(*args, **kwargs)
        self.assertEqual(1, code, out)
        self.assertEqual([], self.fetch_calls)
        return out
    def test_missing_source(self):
        self.assertIn("not a directory", self.refuse(source=self.base / "absent"))
    def test_source_must_be_repo_root(self):
        nested = self.source / "nested"
        nested.mkdir()
        self.assertIn("root", self.refuse(source=nested))
    def test_detached_head(self):
        self.git(["-C", str(self.source), "checkout", "-q", "--detach"])
        out = self.refuse()
        self.assertIn("detached", out)
        self.assertEqual(self.A, self.head())
    def test_feature_branch(self):
        self.git(["-C", str(self.source), "checkout", "-q", "-B", "feature", self.B])
        out = self.refuse()
        self.assertIn("checked out", out)
        self.assertEqual(self.B, self.head())
    def test_untracked_file_is_refused_and_preserved(self):
        note = self.source / "note.txt"
        note.write_text("mine\n")
        out = self.refuse()
        self.assertIn("not clean", out)
        self.assertEqual("mine\n", note.read_text())
        self.assertEqual(self.A, self.head())
    def test_ignored_file_is_refused_and_preserved(self):
        log = self.source / "x.log"
        log.write_text("ignored\n")
        out = self.refuse()
        self.assertIn("not clean", out)
        self.assertTrue(log.exists())
        self.assertEqual(self.A, self.head())
    def test_wrong_origin(self):
        self.git(["-C", str(self.source), "remote", "set-url", "origin",
                  "https://example.invalid/nvdriver.git"])
        self.assertIn("canonical URL", self.refuse())
    def test_second_origin_url_is_refused(self):
        self.git(["-C", str(self.source), "config", "--add", "remote.origin.url",
                  "https://example.invalid/other.git"])
        self.assertIn("canonical URL", self.refuse())
    def test_extra_remote_is_refused(self):
        self.git(["-C", str(self.source), "remote", "add", "upstream",
                  "https://example.invalid/upstream.git"])
        self.assertIn("one remote", self.refuse())
    def test_extra_remote_without_url_is_refused(self):
        self.git(["-C", str(self.source), "config", "remote.upstream.fetch",
                  "+refs/heads/*:refs/remotes/upstream/*"])
        self.assertIn("one remote", self.refuse())
    def test_other_remote_name_is_refused(self):
        self.git(["-C", str(self.source), "config", "remote.Other.url", nv.CANONICAL_URL])
        self.assertIn("one remote", self.refuse())
    def test_url_rewrite_config_is_refused(self):
        self.git(["-C", str(self.source), "config",
                  "url.https://example.invalid/.insteadOf", nv.CANONICAL_URL])
        self.assertIn("unsafe local git config", self.refuse())
    def test_filter_config_is_refused(self):
        self.git(["-C", str(self.source), "config", "filter.evil.smudge", "/bin/true"])
        self.assertIn("unsafe local git config", self.refuse())
    def test_signature_verification_program_is_refused(self):
        self.git(["-C", str(self.source), "config", "merge.verifySignatures", "true"])
        self.assertIn("unsafe local git config", self.refuse())
    def test_included_config_cannot_hide_a_rewrite(self):
        inc = self.base / "include.cfg"
        inc.write_text('[url "https://example.invalid/"]\n'
                       f"\tinsteadOf = {nv.CANONICAL_URL}\n")
        self.git(["-C", str(self.source), "config", "include.path", str(inc)])
        self.assertIn("unsafe local git config", self.refuse())
    def test_assume_unchanged_tracked_file_is_refused(self):
        self.git(["-C", str(self.source), "update-index", "--assume-unchanged", "a.txt"])
        self.write(self.source / "a.txt", "hidden edit\n")
        out = self.refuse()
        self.assertIn("assume-unchanged", out)
        self.assertEqual("hidden edit\n", (self.source / "a.txt").read_text())
        self.assertEqual(self.A, self.head())
    def test_skip_worktree_tracked_file_is_refused(self):
        self.git(["-C", str(self.source), "update-index", "--skip-worktree", "a.txt"])
        self.assertIn("skip-worktree", self.refuse())
    def test_branch_mergeoptions_is_refused(self):
        self.git(["-C", str(self.source), "config", "branch.main.mergeoptions", "--no-ff"])
        self.assertIn("unsafe local git config", self.refuse())
    def test_merge_autostash_is_refused(self):
        self.git(["-C", str(self.source), "config", "merge.autostash", "true"])
        self.assertIn("unsafe local git config", self.refuse())
    def test_worktree_config_is_refused(self):
        self.git(["-C", str(self.source), "config", "extensions.worktreeConfig", "true"])
        self.assertIn("unsafe local git config", self.refuse())
    def test_in_progress_merge_is_refused(self):
        self.write(self.source / ".git" / "MERGE_HEAD", self.B + "\n")
        out = self.refuse()
        self.assertIn("in-progress", out)
        self.assertEqual(self.A, self.head())
    def test_sparse_checkout_is_refused(self):
        self.git(["-C", str(self.source), "config", "core.sparseCheckout", "true"])
        self.assertIn("sparse", self.refuse())
    def test_shallow_checkout_is_refused(self):
        self.write(self.source / ".git" / "shallow", self.A + "\n")
        self.assertIn("shallow", self.refuse())
    def test_local_commit_ahead_is_refused_as_divergence(self):
        self.git(["-C", str(self.source), "commit", "-q", "--allow-empty", "-m", "local"])
        mine = self.head()
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("not an ancestor", out)
        self.assertEqual(mine, self.head())
        self.assertEqual(["main"], self.fetch_calls)
    def test_renamed_default_branch_is_refused(self):
        out = self.refuse(remote=self.remote(("trunk", self.B)))
        self.assertIn("live default", out)
        self.assertEqual(self.A, self.head())

class TransportTests(RepoTest):
    def test_remote_query_uses_canonical_url_from_scratch(self):
        seen = {}
        def fake(args, cwd, timeout=nv.TIMEOUT, allow_file=False, ceiling=None):
            seen.update(args=list(args), cwd=Path(cwd))
            return SimpleNamespace(returncode=0, stderr="",
                                   stdout=f"ref: refs/heads/main\tHEAD\n{self.B}\tHEAD\n")
        old = nv._git
        nv._git = fake
        try:
            self.assertEqual(("main", self.B), nv.remote_head())
        finally:
            nv._git = old
        self.assertEqual(["ls-remote", "--symref", nv.CANONICAL_URL, "HEAD"], seen["args"])
        self.assertFalse((seen["cwd"] / ".git").exists())
    def test_fetch_uses_the_literal_canonical_url_and_no_ref_update(self):
        calls = []
        def fake(args, cwd, timeout=nv.TIMEOUT, allow_file=False, ceiling=None):
            calls.append(list(args))
            if args[0] == "fetch":
                return SimpleNamespace(returncode=0, stderr="", stdout="")
            return SimpleNamespace(returncode=0, stderr="", stdout=self.B + "\n")
        old = nv._git
        nv._git = fake
        try:
            self.assertEqual(self.B, nv.fetch_upstream(Path("/scratch"), "main"))
        finally:
            nv._git = old
        self.assertEqual("fetch", calls[0][0])
        self.assertIn(nv.CANONICAL_URL, calls[0])
        self.assertIn("refs/heads/main:refs/nvdriver/upstream", calls[0])
        self.assertIn("--no-write-fetch-head", calls[0])
    def test_hardening_config_disables_hooks_transports_and_redirects(self):
        for item in ("core.hooksPath=" + os.devnull, "protocol.allow=never",
                     "protocol.https.allow=always", "http.followRedirects=false",
                     "credential.helper=", "submodule.recurse=false",
                     "fetch.recurseSubmodules=false", "gc.auto=0", "merge.ff=only"):
            self.assertIn(item, nv.GIT_CONFIG)
        self.assertNotIn("protocol.file.allow=always", nv.GIT_CONFIG)
    def test_parse_remote_requires_symbolic_branch_and_lowercase_tip(self):
        for output in (f"{self.B}\tHEAD\n",
                       f"ref: refs/tags/v1\tHEAD\n{self.B}\tHEAD\n",
                       f"ref: refs/heads/main\tHEAD\n{self.B.upper()}\tHEAD\n"):
            with self.assertRaises(nv.Stop) as caught:
                nv.parse_remote(output)
            self.assertEqual(nv.FAIL, caught.exception.code)

class CaseVariantRemoteTests(RepoTest):
    def test_case_variant_origin_is_rejected_as_a_different_remote(self):
        self.git(["-C", str(self.source), "remote", "remove", "origin"])
        self.git(["-C", str(self.source), "config", "remote.Origin.url", nv.CANONICAL_URL])
        self.assertEqual("Origin", self.git(["-C", str(self.source), "remote"]).stdout.strip())
        code, out, _ = self.run_check()
        self.assertEqual(1, code, out)
        self.assertIn("one remote", out)
        self.assertEqual(self.A, self.head())
        self.assertNotIn(str(self.source), out)

class UsageTests(unittest.TestCase):
    def test_unknown_option_is_a_failure_not_not_run(self):
        with contextlib.redirect_stderr(io.StringIO()), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(nv.FAIL, nv.main(["--bogus"]))


if __name__ == "__main__":
    unittest.main()
