"""Two-clone tests for the claim ledger on refs/claims/ledger.

A partition (PT-nnnn) is the only claimable unit. Claim state is a git ref that
is not a branch; a clone must fetch it explicitly. Every remote here is a
disposable local bare repository.
"""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = str(ROOT / "scripts" / "slice_ledger.py")
PART = str(ROOT / "scripts" / "slice_partitions.py")
CLAIM_REF = "refs/claims/ledger"

REG = [
    {"id": "SL-0001", "alias": "A", "change": "pkg-a", "depends_on": []},
    {"id": "SL-0002", "alias": "B", "change": "pkg-b", "depends_on": ["SL-0001"]},
]
PARTS = [
    {"id": "PT-0001", "slice": "SL-0001", "change": "pkg-a",
     "requirements": ["pkg-a:r1"], "tasks": ["TK-0001"], "depends_on": [],
     "title": "scope one"},
    {"id": "PT-0002", "slice": "SL-0002", "change": "pkg-b",
     "requirements": ["pkg-b:r1"], "tasks": ["TK-0002"], "depends_on": [],
     "title": "scope two"},
]
DISPOS = [
    {"change": "pkg-a", "slice": "SL-0001", "disposition": "active", "note": "test"},
    {"change": "pkg-b", "slice": "SL-0002", "disposition": "active", "note": "test"},
]


def sh(cwd, *cmd, env=None):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True,
                          env=dict(os.environ, **(env or {})))


class LedgerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = Path(self.tmp.name)
        sh(t, "git", "init", "-q", "--bare", "-b", "main", "origin.git")
        self.a, self.b = str(t / "a"), str(t / "b")
        sh(t, "git", "clone", "-q", "origin.git", "a")
        self.ident(self.a)
        sh(self.a, "git", "checkout", "-q", "-b", "main")
        sl = t / "a/openspec/slices"
        sl.mkdir(parents=True)
        for name, rows in (("registry", REG), ("partitions", PARTS), ("dispositions", DISPOS)):
            (sl / (name + ".jsonl")).write_text("".join(json.dumps(r) + "\n" for r in rows))
        tasks, bindings = [], []
        for p in PARTS:
            for tk in p["tasks"]:
                tasks.append({"tk": tk, "change": p["change"], "task": None,
                              "section": p["title"], "checked": False,
                              "text_sha256": hashlib.sha256(tk.encode()).hexdigest(),
                              "summary": "fixture task"})
            for req in p["requirements"]:
                bindings.append({"requirement": req, "reqid": req.split(":")[-1],
                                 "change": p["change"], "title": "fixture requirement",
                                 "tasks": p["tasks"], "resolved": True,
                                 "binding": "traceability",
                                 "sources": {tk: "fixture" for tk in p["tasks"]},
                                 "spec_path": "fixture/spec.md",
                                 "spec_sha256": hashlib.sha256(req.encode()).hexdigest(),
                                 "partition": p["id"], "slice": p["slice"],
                                 "binding_complete": True})
        for name, rows in (("task-map", tasks), ("requirement-tasks", bindings)):
            (sl / (name + ".jsonl")).write_text("".join(json.dumps(r) + "\n" for r in rows))
        (t / "a/note.md").write_text("PASS\n")
        sh(self.a, "git", "add", ".")
        sh(self.a, "git", "commit", "-qm", "registry")
        sh(self.a, "git", "push", "-q", "origin", "main")
        sh(t, "git", "clone", "-q", "origin.git", "b")
        self.ident(self.b)
        self.ok(self.part(self.a, "init"))

    def tearDown(self):
        self.tmp.cleanup()

    def ident(self, d):
        sh(d, "git", "config", "user.name", "t")
        sh(d, "git", "config", "user.email", "t@example.invalid")

    def part(self, d, *args, env=None):
        return sh(d, sys.executable, PART, *args, env=env)

    def ledger(self, d, *args, env=None):
        return sh(d, sys.executable, TOOL, *args, env=env)

    def ok(self, p):
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        return p

    def test_claim_lands_on_the_claim_ref_not_a_branch(self):
        p = self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        handle = p.stdout.rsplit(" ", 1)[-1].rstrip(")\n")
        self.assertRegex(handle, r"^[0-9a-f]{12}$")
        refs = sh(self.a, "git", "ls-remote", "origin").stdout
        self.assertIn(CLAIM_REF, refs)
        self.assertNotIn("refs/heads/claims/", refs)
        self.assertNotIn("refs/heads/slice-ledger", refs)
        # The pushed revision is the verified tip of the claim ref.
        local = sh(self.a, "git", "rev-parse", CLAIM_REF).stdout.strip()
        remote = sh(self.a, "git", "ls-remote", "origin", CLAIM_REF).stdout.split()
        self.assertEqual(remote, [local, CLAIM_REF])
        event = json.loads(sh(self.a, "git", "show",
                              CLAIM_REF + ":partitions/PT-0001.jsonl").stdout.splitlines()[0])
        self.assertEqual((event["type"], event["claim"]), ("claim", handle))

    def test_second_claim_is_rejected(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        p = self.part(self.b, "claim", "PT-0001", "--agent", "two")
        self.assertEqual(p.returncode, 10, p.stdout + p.stderr)
        self.ok(self.part(self.b, "check"))

    def test_concurrent_claims_have_one_winner(self):
        procs = []
        for i in range(6):
            d = str(Path(self.tmp.name) / ("c%d" % i))
            sh(self.tmp.name, "git", "clone", "-q", "origin.git", d)
            self.ident(d)
            procs.append(subprocess.Popen([sys.executable, PART, "claim", "PT-0001",
                                           "--agent", "r%d" % i],
                                          cwd=d, stdout=subprocess.PIPE, stderr=subprocess.PIPE))
        codes = []
        for p in procs:
            p.communicate()
            codes.append(p.returncode)
        self.assertEqual(codes.count(0), 1, codes)
        self.assertTrue(set(codes) <= {0, 10, 13}, codes)
        self.ok(self.part(self.a, "check"))

    def test_slice_level_claim_is_refused(self):
        for tool in (PART, TOOL):
            p = sh(self.a, sys.executable, tool, "claim", "SL-0001", "--agent", "one")
            self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
            self.assertIn("partition", p.stderr)
        self.assertEqual(sh(self.a, "git", "ls-remote", "origin", CLAIM_REF)
                         .stdout.splitlines(), self._tip_only())

    def _tip_only(self):
        tip = sh(self.a, "git", "rev-parse", CLAIM_REF).stdout.strip()
        return ["%s\t%s" % (tip, CLAIM_REF)]

    def test_hand_edited_ref_fails_gate(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        sh(self.b, "git", "fetch", "-q", "origin", "+%s:%s" % (CLAIM_REF, CLAIM_REF))
        sh(self.b, "git", "checkout", "-q", "-B", "audit", CLAIM_REF)
        path = Path(self.b, "partitions/PT-0001.jsonl")
        e = {"type": "accept", "slice": "PT-0001", "partition": "PT-0001", "agent": "x",
             "ts": "2026-01-01T00:00:00Z", "note": "note.md", "commit": "HEAD"}
        with path.open("a") as f:
            f.write(json.dumps(e) + "\n")
        sh(self.b, "git", "add", "partitions/PT-0001.jsonl")
        sh(self.b, "git", "commit", "-qm", "cheat")
        sh(self.b, "git", "push", "-q", "origin", "HEAD:" + CLAIM_REF)
        self.assertEqual(self.part(self.a, "check").returncode, 1)

    def test_review_path_unlocks_a_dependency(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one",
                          "--evidence", "note.md"))
        self.assertEqual(self.part(self.a, "accept", "PT-0001", "--agent", "one",
                                   "--note", "note.md").returncode, 1)
        self.ok(self.part(self.b, "accept", "PT-0001", "--agent", "rev", "--note", "note.md"))
        self.ok(self.part(self.b, "claim", "PT-0002", "--agent", "two"))
        self.ok(self.part(self.b, "check"))

    def test_slice_state_is_derived_from_partitions(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one",
                          "--evidence", "note.md"))
        self.ok(self.part(self.b, "accept", "PT-0001", "--agent", "rev", "--note", "note.md"))
        board = self.ok(self.ledger(self.b, "board")).stdout
        self.assertRegex(board, r"SL-0001\s+\| A\s+\| accepted")

    def test_unreachable_remote_fails_closed(self):
        sh(self.a, "git", "remote", "set-url", "origin", "/nonexistent")
        self.assertEqual(self.part(self.a, "claim", "PT-0001", "--agent", "one").returncode, 12)
        self.assertEqual(self.part(self.a, "check").returncode, 1)

    def test_no_registry_is_not_run(self):
        self.assertEqual(self.ledger(self.a, "--registry-ref", "nope", "check").returncode, 3)


if __name__ == "__main__":
    unittest.main()
