#!/usr/bin/env python3
"""Targeted regression tests for collaborative work-slice tooling."""
import io
import os
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import collaboration  # noqa: E402
import collaboration_view  # noqa: E402
import slice_ledger  # noqa: E402
import slice_partition_replay  # noqa: E402
import slice_partition_store  # noqa: E402
import slice_sessions  # noqa: E402


def _git(cwd: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", str(cwd), *args],
        capture_output=True,
        text=True,
        check=True,
    )


class TestSliceTechRegressions(unittest.TestCase):
    def test_partition_board_table_separator_has_no_double_pipe(self):
        reg = {"SL-0001": {"id": "SL-0001", "change": "pkg", "depends_on": [], "blocked_on": []}}
        parts = {
            "PT-0001": {
                "id": "PT-0001",
                "slice": "SL-0001",
                "change": "pkg",
                "title": "First",
                "depends_on": [],
                "blocked_on": [],
                "tasks": ["TK-0001"],
                "requirements": ["pkg:r1"],
            }
        }
        parents = {"SL-0001": slice_ledger.baseline(reg["SL-0001"])}
        parts_st = {"PT-0001": slice_ledger.baseline({})}
        md = slice_partition_store.board(reg, parts, parents, parts_st)
        self.assertNotIn("||", md)
        self.assertIn("| --- | --- | --- | --- | --- |", md)

    def test_parent_unmet_blockers_surface_in_partition_status_and_board(self):
        reg = {
            "SL-0005": {"id": "SL-0005", "change": "core", "depends_on": [], "blocked_on": []},
            "SL-0006": {
                "id": "SL-0006",
                "change": "core",
                "depends_on": ["SL-0005"],
                "blocked_on": ["D-LI-02"],
            },
        }
        parts = {
            "PT-0001": {
                "id": "PT-0001",
                "slice": "SL-0006",
                "change": "core",
                "title": "Graph ownership",
                "depends_on": [],
                "blocked_on": [],
                "tasks": ["TK-0001"],
                "requirements": ["core:r1"],
            }
        }
        disp = {"core": {"change": "core", "disposition": "active"}}
        parents = {sid: slice_ledger.baseline(row) for sid, row in reg.items()}
        parts_st = {"PT-0001": slice_ledger.baseline({})}

        view = collaboration_view.status(reg, parts, disp, parents, parts_st)
        pt = view["partitions"]["PT-0001"]
        self.assertFalse(pt["claimable"])
        self.assertEqual(pt["waiting_on"], ["SL-0005", "D-LI-02"])

        md = slice_partition_store.board(reg, parts, parents, parts_st)
        self.assertIn("SL-0005, D-LI-02", md)

    def test_collaboration_checkin_accepts_slice_agent_env_var(self):
        with mock.patch.dict(os.environ, {"SLICE_AGENT": "env-worker"}, clear=False):
            ns = collaboration.parser().parse_args(
                ["check-in", "PT-0001", "--evidence", "docs/qa/note.md"]
            )
            self.assertEqual(ns.agent, "env-worker")
            self.assertEqual(ns.unit, "PT-0001")
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop("SLICE_AGENT", None)
            with self.assertRaises(collaboration.Usage):
                collaboration.parser().parse_args(
                    ["check-in", "PT-0001", "--evidence", "docs/qa/note.md"]
                )

    def test_replay_check_prints_each_finding_once(self):
        fake_store = mock.MagicMock()
        fake_store.led.tip.return_value = "a" * 40
        fake_store.meta.return_value = (
            {"SL-0001": {"id": "SL-0001", "depends_on": ["SL-9999"], "blocked_on": []}},
            {},
            {},
        )
        fake_git = mock.MagicMock()

        def git_side_effect(*args, **kwargs):
            res = mock.MagicMock(returncode=0, stdout="")
            if args[:2] == ("rev-parse", "--is-shallow-repository"):
                res.stdout = "false\n"
            elif args[:2] == ("log", "--reverse"):
                res.stdout = ""
            return res

        fake_git.side_effect = git_side_effect
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(slice_partition_replay.ledger, "git", fake_git):
            with redirect_stdout(out), redirect_stderr(err):
                rc = slice_partition_replay.check(fake_store)
        self.assertEqual(rc, 1)
        lines = [ln for ln in err.getvalue().splitlines() if "SL-9999" in ln]
        self.assertEqual(len(lines), 1, err.getvalue())

    def test_part_state_does_not_reload_partitions_jsonl_per_session_event(self):
        store = slice_partition_store.Store.__new__(slice_partition_store.Store)
        store.ref = "origin/main"
        part_row = {"id": "PT-0001", "slice": "SL-0006", "tasks": ["TK-0001"]}
        events = [
            {
                "type": "claim",
                "slice": "PT-0001",
                "partition": "PT-0001",
                "agent": "holder-a",
                "claim": "0123456789ab",
                "ts": "2026-12-28T00:00:00Z",
            },
            {
                "type": "session-start",
                "slice": "PT-0001",
                "partition": "PT-0001",
                "agent": "worker-1",
                "worker": "worker-1",
                "parent_agent": "holder-a",
                "claim": "0123456789ab",
                "session_id": "WRK-0123456789ab",
                "tasks": ["TK-0001"],
                "ts": "2026-12-28T00:01:00Z",
            },
            {
                "type": "session-heartbeat",
                "slice": "PT-0001",
                "partition": "PT-0001",
                "agent": "worker-1",
                "worker": "worker-1",
                "parent_agent": "holder-a",
                "claim": "0123456789ab",
                "session_id": "WRK-0123456789ab",
                "ts": "2026-12-28T00:02:00Z",
            },
        ]
        with mock.patch.object(store, "v2_events", return_value=events), mock.patch.object(
            store, "_jsonl", return_value=[part_row]
        ) as jsonl_mock:
            st = store.part_state("a" * 40, "PT-0001", part_row=part_row)
            self.assertEqual(st["sessions"]["WRK-0123456789ab"]["state"], "active")
            self.assertEqual(jsonl_mock.call_count, 0)

            st2 = store.part_state("a" * 40, "PT-0001")
            self.assertEqual(st2["sessions"]["WRK-0123456789ab"]["state"], "active")
            self.assertEqual(jsonl_mock.call_count, 1)

    def test_session_checkin_validates_before_pushing_remote_branch(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_p = Path(tmp)
            bare = tmp_p / "origin.git"
            bare.mkdir()
            _git(bare, "init", "--bare", "-b", "main")
            work = tmp_p / "work"
            _git(tmp_p, "clone", str(bare), str(work))
            _git(work, "config", "user.name", "Tester")
            _git(work, "config", "user.email", "test@example.invalid")
            _git(work, "checkout", "-B", "work/child-1")
            (work / "a.txt").write_text("one\n", encoding="utf-8")
            _git(work, "add", "a.txt")
            _git(work, "commit", "-m", "first")
            first_sha = _git(work, "rev-parse", "HEAD").stdout.strip()
            (work / "b.txt").write_text("two\n", encoding="utf-8")
            _git(work, "add", "b.txt")
            _git(work, "commit", "-m", "second")

            old_cwd = os.getcwd()
            os.chdir(work)
            try:
                fake_store = mock.MagicMock()
                fake_store.led.remote = "origin"
                fake_store.led.tip.return_value = "a" * 40
                reg = {"SL-0006": {"id": "SL-0006", "change": "core"}}
                parts = {"PT-0001": {"id": "PT-0001", "slice": "SL-0006", "tasks": ["TK-0001"]}}
                fake_store.meta.return_value = (reg, parts, {})
                pt_state = {
                    "state": "claimed",
                    "holder": "holder-a",
                    "claim": "0123456789ab",
                    "scope_sha256": None,
                    "sessions": {
                        "WRK-0123456789ab": {
                            "id": "WRK-0123456789ab",
                            "worker": "worker-1",
                            "parent_agent": "holder-a",
                            "parent_claim": "0123456789ab",
                            "state": "active",
                            "tasks": ["TK-0001"],
                            "since": "2026-12-28T00:00:00Z",
                            "last": "2026-12-28T00:00:00Z",
                        }
                    },
                }
                fake_store.all_states.return_value = (
                    {"SL-0006": {"state": "proposed"}},
                    {"PT-0001": pt_state},
                )

                # Missing evidence file must refuse BEFORE pushing work/child-1.
                args_missing = mock.MagicMock(
                    command="session-check-in",
                    partition="PT-0001",
                    agent="holder-a",
                    worker="worker-1",
                    operator=None,
                    claim="0123456789ab",
                    session="WRK-0123456789ab",
                    commit="HEAD",
                    summary="done",
                    evidence=["does-not-exist.md"],
                    push=True,
                )
                with self.assertRaises(slice_ledger.Refused):
                    slice_sessions.invoke(fake_store, args_missing)
                self.assertEqual(_git(work, "ls-remote", "--heads", "origin").stdout.strip(), "")

                # --push with --commit != HEAD must refuse BEFORE pushing.
                args_old = mock.MagicMock(
                    command="session-check-in",
                    partition="PT-0001",
                    agent="holder-a",
                    worker="worker-1",
                    operator=None,
                    claim="0123456789ab",
                    session="WRK-0123456789ab",
                    commit=first_sha,
                    summary="done",
                    evidence=["a.txt"],
                    push=True,
                )
                with self.assertRaises(slice_ledger.Refused) as ctx:
                    slice_sessions.invoke(fake_store, args_old)
                self.assertIn("match HEAD", str(ctx.exception))
                self.assertEqual(_git(work, "ls-remote", "--heads", "origin").stdout.strip(), "")

                # Wrong worker fails state_rules.apply BEFORE pushing.
                args_wrong_worker = mock.MagicMock(
                    command="session-check-in",
                    partition="PT-0001",
                    agent="holder-a",
                    worker="worker-other",
                    operator=None,
                    claim="0123456789ab",
                    session="WRK-0123456789ab",
                    commit="HEAD",
                    summary="done",
                    evidence=["b.txt"],
                    push=True,
                )
                with self.assertRaises(slice_ledger.Refused) as ctx2:
                    slice_sessions.invoke(fake_store, args_wrong_worker)
                self.assertIn("does not own this session", str(ctx2.exception))
                self.assertEqual(_git(work, "ls-remote", "--heads", "origin").stdout.strip(), "")
            finally:
                os.chdir(old_cwd)


if __name__ == "__main__":
    unittest.main()
