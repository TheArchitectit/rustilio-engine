"""Two-clone tests for scripts/slice_ledger.py against a local bare remote."""
import json, os, subprocess, sys, tempfile, time, unittest
from pathlib import Path

TOOL = str(Path(__file__).resolve().parents[1] / "scripts" / "slice_ledger.py")
REG = [{"id": "SL-0001", "alias": "A", "depends_on": []},
       {"id": "SL-0002", "alias": "B", "depends_on": ["SL-0001"]},
       {"id": "SL-0003", "alias": "C", "depends_on": []},
       {"id": "SL-0004", "alias": "D", "depends_on": [], "blocked_on": ["D-LI-03"]}]


def sh(cwd, *cmd, env=None):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, env=dict(os.environ, **(env or {})))


class LedgerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = Path(self.tmp.name)
        sh(t, "git", "init", "-q", "--bare", "-b", "main", "origin.git")
        self.a, self.b = str(t / "a"), str(t / "b")
        sh(t, "git", "clone", "-q", "origin.git", "a")
        self.ident(self.a)
        sh(self.a, "git", "checkout", "-q", "-b", "main")
        (t / "a/openspec/slices").mkdir(parents=True)
        (t / "a/openspec/slices/registry.jsonl").write_text("".join(json.dumps(r) + "\n" for r in REG))
        (t / "a/note.md").write_text("PASS\n")
        sh(self.a, "git", "add", "."); sh(self.a, "git", "commit", "-qm", "registry")
        sh(self.a, "git", "push", "-q", "origin", "main")
        sh(t, "git", "clone", "-q", "origin.git", "b")
        self.ident(self.b)
        self.ok(self.tool(self.a, "init"))

    def tearDown(self):
        self.tmp.cleanup()

    def ident(self, d):
        sh(d, "git", "config", "user.name", "t"); sh(d, "git", "config", "user.email", "t@example.invalid")

    def tool(self, d, *args, env=None):
        return sh(d, sys.executable, TOOL, *args, env=env)

    def ok(self, p):
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        return p

    def test_claim_wrapper_uses_main_or_refuses_before_claim(self):
        wrapper = str(Path(TOOL).with_name("claim-set.sh"))
        code = Path(self.a, "scripts/slice_ledger.py")
        code.parent.mkdir()
        for name in ("slice_ledger.py", "slice_bridge.py", "slice_routing.py"):
            (code.parent / name).write_bytes(Path(TOOL).with_name(name).read_bytes())
        for args in [("add", "."), ("commit", "-qm", "ledger"), ("push", "origin", "main")]:
            self.ok(sh(self.a, "git", *args))
        self.ok(sh(self.b, "git", "branch", "work/a"))
        cmd = ["bash", wrapper, "A", "--agent", "one"]
        # A foreign base and a chosen slug are both refused before any claim;
        # the branch name comes from the claim itself.
        for extra in [["--base", "origin/other"], ["--slug", "new"]]:
            self.assertEqual(sh(self.b, *cmd, *extra).returncode, 2)
        self.ok(sh(self.b, *cmd))
        claim = Path(self.b, ".git", "slice-claims", "SL-0001").read_text().strip()
        branch = sh(self.b, "git", "branch", "--show-current").stdout.strip()
        self.assertRegex(branch, r"^work/\d{4}-\d{2}-\d{2}-sl-0001-%s$" % claim)
        self.assertEqual(sh(self.b, "git", "rev-parse", "HEAD").stdout,
                         sh(self.a, "git", "rev-parse", "HEAD").stdout)
        self.ok(self.tool(self.b, "release", "A", "--agent", "one", "--reason", "done"))

    def test_status_reads_a_set_from_the_ledger(self):
        # The gate and retire-work.sh learn a claim's state through this call;
        # a set (SL) lives in the ledger, a partition (PT) in the registry.
        Path(self.a, "scripts").mkdir(exist_ok=True)
        for name in ("collaboration.py", "collaboration_sessions.py", "slice_ledger.py",
                     "slice_bridge.py", "slice_routing.py"):
            Path(self.a, "scripts", name).write_bytes(Path(TOOL).with_name(name).read_bytes())
        claim = self.ok(self.tool(self.a, "claim", "SL-0001", "--agent", "one")).stdout
        handle = __import__("re").search(r"claim ([0-9a-f]{12})", claim).group(1)
        p = self.ok(sh(self.a, sys.executable, "-B", "scripts/collaboration.py", "status", "SL-0001"))
        state = json.loads(p.stdout)["status"]
        self.assertEqual((state["state"], state["claim"]), ("claimed", handle))
        p = sh(self.a, sys.executable, "-B", "scripts/collaboration.py", "status", "SL-0009")
        self.assertEqual(p.returncode, 2)
        self.assertEqual(json.loads(p.stdout)["ok"], False)

    def test_second_claim_is_rejected(self):
        self.ok(self.tool(self.a, "claim", "SL-0001", "--agent", "one"))
        p = self.tool(self.b, "claim", "SL-0001", "--agent", "two")
        self.assertEqual(p.returncode, 10, p.stdout + p.stderr)
        self.ok(self.tool(self.b, "check"))

    def test_concurrent_claims_have_one_winner(self):
        procs = []
        for i in range(6):
            d = str(Path(self.tmp.name) / ("c%d" % i))
            sh(self.tmp.name, "git", "clone", "-q", "origin.git", d); self.ident(d)
            procs.append(subprocess.Popen([sys.executable, TOOL, "claim", "SL-0001", "--agent", "r%d" % i],
                                          cwd=d, stdout=subprocess.PIPE, stderr=subprocess.PIPE))
        codes = []
        for p in procs:
            p.communicate(); codes.append(p.returncode)
        self.assertEqual(codes.count(0), 1, codes)
        self.assertTrue(set(codes) <= {0, 10, 13}, codes)
        self.ok(self.tool(self.a, "check"))

    def test_stale_tip_push_is_rejected_by_git(self):
        sh(self.b, "git", "fetch", "-q", "origin")
        old = sh(self.b, "git", "rev-parse", "origin/slice-ledger").stdout.strip()
        self.ok(self.tool(self.a, "claim", "SL-0001", "--agent", "one"))
        tree = sh(self.b, "git", "rev-parse", old + "^{tree}").stdout.strip()
        new = sh(self.b, "git", "commit-tree", tree, "-p", old, "-m", "late").stdout.strip()
        p = sh(self.b, "git", "push", "origin", new + ":refs/heads/slice-ledger")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("rejected", p.stderr)

    def test_unmet_dependency_and_blocker(self):
        self.assertEqual(self.tool(self.a, "claim", "SL-0002", "--agent", "one").returncode, 11)
        self.assertEqual(self.tool(self.a, "claim", "SL-0004", "--agent", "one").returncode, 11)

    def test_review_path_unlocks_dependency(self):
        self.ok(self.tool(self.a, "claim", "SL-0001", "--agent", "one"))
        self.ok(self.tool(self.a, "submit", "SL-0001", "--agent", "one", "--evidence", "note.md"))
        self.assertEqual(self.tool(self.a, "accept", "SL-0001", "--agent", "one", "--note", "note.md").returncode, 1)
        self.ok(self.tool(self.b, "accept", "SL-0001", "--agent", "rev", "--note", "note.md"))
        self.ok(self.tool(self.b, "claim", "SL-0002", "--agent", "two"))
        self.ok(self.tool(self.b, "check"))

    def test_stale_release(self):
        then = {"SLICE_LEDGER_TEST_NOW": "2026-01-01T00:00:00Z"}
        self.ok(self.tool(self.a, "claim", "SL-0001", "--agent", "one", env=then))
        early = {"SLICE_LEDGER_TEST_NOW": "2026-01-02T23:00:00Z"}
        self.assertEqual(self.tool(self.b, "release", "SL-0001", "--agent", "two", "--reason", "x", env=early).returncode, 1)
        self.ok(self.tool(self.b, "release", "SL-0001", "--agent", "two", "--reason", "stale",
                          env={"SLICE_LEDGER_TEST_NOW": "2026-01-03T01:00:00Z"}))
        self.ok(self.tool(self.b, "claim", "SL-0001", "--agent", "two"))
        p = self.tool(self.a, "submit", "SL-0001", "--agent", "one", "--evidence", "note.md")
        self.assertEqual(p.returncode, 1, "old holder must not write after release")
        self.ok(self.tool(self.a, "check"))

    def test_run_releases_on_success_and_failure(self):
        p = self.ok(self.tool(self.a, "run", "SL-0001", "--agent", "openclaw", "--job", "j", "--", "true"))
        self.assertEqual(p.stdout.strip(), "NO_REPLY")
        p = self.tool(self.a, "run", "SL-0001", "--agent", "openclaw", "--job", "j", "--", "sh", "-c", "exit 7")
        self.assertEqual(p.returncode, 7)
        self.assertIn("FAILED", p.stdout)
        self.ok(self.tool(self.b, "claim", "SL-0001", "--agent", "two"))

    def test_run_does_not_start_when_held(self):
        self.ok(self.tool(self.a, "claim", "SL-0001", "--agent", "one"))
        marker = Path(self.tmp.name) / "ran"
        p = self.tool(self.b, "run", "SL-0001", "--agent", "openclaw", "--job", "j", "--", "touch", str(marker))
        self.assertEqual(p.returncode, 10)
        self.assertIn("NOT STARTED", p.stdout)
        self.assertFalse(marker.exists())

    def test_job_that_submits_itself_is_not_released(self):
        cmd = [sys.executable, TOOL, "submit", "SL-0001", "--agent", "openclaw", "--evidence", "note.md"]
        p = self.ok(self.tool(self.a, "run", "SL-0001", "--agent", "openclaw", "--job", "j",
                              "--heartbeat-minutes", "0.02", "--", "sh", "-c", " ".join(cmd) + " && sleep 4"))
        self.assertEqual(p.stdout.strip(), "NO_REPLY")
        self.assertIn("in_review", self.tool(self.b, "status", "SL-0001").stdout)

    def test_terminated_job_releases_and_stops_child(self):
        marker = Path(self.tmp.name) / "late"
        p = subprocess.Popen([sys.executable, TOOL, "run", "SL-0001", "--agent", "openclaw", "--job", "j", "--",
                              "sh", "-c", "sleep 8; touch %s" % marker], cwd=self.a, stdout=subprocess.PIPE, text=True)
        for _ in range(50):
            time.sleep(0.2)
            if "claimed by openclaw" in self.tool(self.b, "status", "SL-0001").stdout:
                break
        p.terminate()
        out, _ = p.communicate(timeout=30)
        self.assertEqual(p.returncode, 143, out)
        time.sleep(9)
        self.assertFalse(marker.exists())
        self.ok(self.tool(self.b, "claim", "SL-0001", "--agent", "two"))

    def test_unreachable_remote_fails_closed(self):
        sh(self.a, "git", "remote", "set-url", "origin", "/nonexistent")
        self.assertEqual(self.tool(self.a, "claim", "SL-0001", "--agent", "one").returncode, 12)
        self.assertEqual(self.tool(self.a, "check").returncode, 1)

    def test_hand_edited_ledger_fails_gate(self):
        sh(self.b, "git", "fetch", "-q", "origin")
        sh(self.b, "git", "checkout", "-q", "-b", "l", "origin/slice-ledger")
        Path(self.b, "events").mkdir(exist_ok=True)
        e = {"type": "accept", "slice": "SL-0001", "agent": "x", "ts": "2026-01-01T00:00:00Z", "note": "note.md", "commit": "HEAD"}
        Path(self.b, "events/SL-0001.jsonl").write_text(json.dumps(e) + "\n")
        sh(self.b, "git", "add", "events"); sh(self.b, "git", "commit", "-qm", "cheat")
        self.ok(sh(self.b, "git", "push", "-q", "origin", "l:slice-ledger"))
        self.assertEqual(self.tool(self.a, "check").returncode, 1)

    def test_no_registry_is_not_run(self):
        self.assertEqual(self.tool(self.a, "--registry-ref", "nope", "check").returncode, 3)


if __name__ == "__main__":
    unittest.main()
