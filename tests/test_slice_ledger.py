# completion audit wiring (2027-01-01): requirements this file proves.
# spec: gate-wire-06, recover-cpu-verification-04, test-evidence-discipline-01, test-evidence-discipline-04
#   gate-wire-06 - Work branches are dated and closed
#   recover-cpu-verification-04 - Coverage is evidenced by an exact named test execution
#   test-evidence-discipline-01 - Accepted behavior names the tests executed at the accepted commit
#   test-evidence-discipline-04 - GPU-executed evidence is the second mandatory leg

"""Two-clone tests for the claim ledger on refs/claims/ledger.

A partition (PT-nnnn) is the only claimable unit. Claim state is a git ref that
is not a branch; a clone must fetch it explicitly. Every remote here is a
disposable local bare repository.
"""
import hashlib
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import types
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
        (t / "a/note.md").write_text(
            "PASS\n\nTests executed:\n"
            "- tests/test_fixture.py::Fixture.test_evidence\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::rows.request-id-join\n")
        (t / "a/bare.md").write_text("PASS at this commit.\n")
        (t / "a/checkonly.md").write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py::Fixture.test_evidence\n")
        (t / "a/absent.md").write_text(
            "PASS\n\nTests executed:\n- tests/test_missing.py::Fixture.test_nothing\n")
        (t / "a/nogpu.md").write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py::Fixture.test_evidence\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::rows.no-such-row\n")
        (t / "a/cpu.md").write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py::Fixture.test_evidence\n"
            "\nGPU tests executed:\n- tests/test_fixture.py\n")
        (t / "a/othercommit.md").write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py::Fixture.test_evidence\n"
            "\nGPU tests executed:\n- evidence/gpu-battery.md\n")
        (t / "a/evidence").mkdir()
        (t / "a/evidence/gpu-battery.md").write_text(
            "battery at 1111111111111111111111111111111111111111: PASS\n")
        (t / "a/selectorless.md").write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py::Fixture.test_not_here\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::rows.request-id-join\n")
        (t / "a/tests").mkdir()
        (t / "a/tests/test_fixture.py").write_text(
            "class Fixture:\n    def test_evidence(self):\n        pass\n")
        (t / "a/scripts").mkdir()
        (t / "a/scripts/run-gpu-tests.sh").write_text(
            "#!/usr/bin/env bash\nrow() { printf '%s\\n' \"$1|$2\"; }\n"
            "row rows.request-id-join rows PASS\n"
            "for fixture in bigram residual contextual; do\n"
            "  row \"fixtures.cuda.$fixture\" fixtures PASS \"matches the CPU oracle\"\n"
            "done\n")
        (t / "a/scripts/run-gpu-workload.sh").write_text(
            "#!/usr/bin/env bash\nrow() { printf '%s\\n' \"$1|$2\"; }\n"
            "row \"cells.$cell\" cells PASS \"a workload cell ran\"\n")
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

    ENFORCEMENT = ("                for gpu in (False, True):\n"
                   "                    error = evidence_error(sha, [extra.get(\"note\")] + st[\"evidence\"], gpu=gpu)\n"
                   "                    if error:\n"
                   "                        raise Refused(1, \"%s is unclaimable: %s\" % (pt, error))\n")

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

    def test_scrub_displaced_accept_resolves_through_the_recorded_map(self):
        # History-reconciliation provision (2027-01-01): an ordered history
        # rewrite moves every accepted commit off the integration line. A row
        # that names the pre-rewrite commit resolves through the recorded
        # successor map to its content-equivalent successor, which must land
        # and carry the reviewer note.
        (Path(self.a) / "review-scrub.md").write_text("review of the accepted work\n")
        sh(self.a, "git", "add", "review-scrub.md")
        sh(self.a, "git", "commit", "-qm", "the accepted work and its review note")
        new = sh(self.a, "git", "rev-parse", "HEAD").stdout.strip()
        tree = sh(self.a, "git", "rev-parse", new + "^{tree}").stdout.strip()
        old = sh(self.a, "git", "commit-tree", tree, "-m", "pre-rewrite twin").stdout.strip()
        row = {"id": "SL-0098", "alias": "Scrubbed", "change": "pkg-a", "depends_on": [],
               "integration": "main",
               "baseline": {"state": "accepted", "commit": old, "note": "review-scrub.md"}}
        reg = Path(self.a) / "openspec/slices/registry.jsonl"
        reg.write_text(reg.read_text() + json.dumps(row) + "\n")
        (Path(self.a) / "openspec/slices/scrub-map-test.json").write_text(
            json.dumps({"schema": "slices.scrub-map/v1", "pairs": {old: new}}))
        sh(self.a, "git", "add", "openspec/slices")
        sh(self.a, "git", "commit", "-qm", "record the successor map")
        sh(self.a, "git", "push", "-q", "origin", "main")
        self.ok(self.ledger(self.a, "check"))

    def test_scrub_displaced_accept_without_a_recorded_successor_still_fails(self):
        # The negative control: the provision reconciles only what a recorded
        # map entry reconciles. A displaced commit with no successor is still
        # an accepted commit that is not on the integration line.
        (Path(self.a) / "review-scrub2.md").write_text("review of other work\n")
        sh(self.a, "git", "add", "review-scrub2.md")
        sh(self.a, "git", "commit", "-qm", "other accepted work")
        new = sh(self.a, "git", "rev-parse", "HEAD").stdout.strip()
        tree = sh(self.a, "git", "rev-parse", new + "^{tree}").stdout.strip()
        old = sh(self.a, "git", "commit-tree", tree, "-m", "unmapped twin").stdout.strip()
        row = {"id": "SL-0099", "alias": "Unmapped", "change": "pkg-a", "depends_on": [],
               "integration": "main",
               "baseline": {"state": "accepted", "commit": old, "note": "review-scrub2.md"}}
        reg = Path(self.a) / "openspec/slices/registry.jsonl"
        reg.write_text(reg.read_text() + json.dumps(row) + "\n")
        sh(self.a, "git", "add", "openspec/slices")
        sh(self.a, "git", "commit", "-qm", "an unmapped displaced row")
        sh(self.a, "git", "push", "-q", "origin", "main")
        self.assertEqual(self.ledger(self.a, "check").returncode, 1)

    def test_accept_takes_a_record_that_names_both_legs(self):
        self.ok(self.accepted("note.md"))
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "accepted")

    # spec: test-evidence-discipline-02
    def test_accept_without_named_tests_is_refused(self):
        p = self.accepted("bare.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("Tests executed", p.stderr)
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "in_review", "a refused accept wrote no event")

    def test_accept_without_gpu_tests_is_refused(self):
        # The check-path leg alone is not enough: the GPU leg is mandatory.
        p = self.accepted("checkonly.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("GPU tests executed", p.stderr)
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "in_review")

    def test_accept_refuses_a_test_absent_from_the_tree(self):
        p = self.accepted("absent.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("tests/test_missing.py", p.stderr)

    def test_accept_refuses_a_gpu_row_the_runner_does_not_emit(self):
        p = self.accepted("nogpu.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("rows.no-such-row", p.stderr)

    def test_accept_refuses_a_cpu_test_file_as_the_gpu_leg(self):
        # The reviewer's record: the same ordinary test file in both sections.
        p = self.accepted("cpu.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("is not GPU evidence", p.stderr)
        self.assertIn("scripts/run-gpu-tests.sh", p.stderr)
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "in_review", "a refused accept wrote no event")

    def test_accept_refuses_a_bare_substring_as_a_gpu_row(self):
        # The runner's text contains the letters s, e, row and PASS; a selector
        # that is a substring of that text is not a row the runner emits.
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        for selector in ("s", "e", "row", "PASS"):
            with self.subTest(selector=selector):
                note = "bare-%s.md" % selector
                (Path(self.a) / note).write_text(
                    "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
                    "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::%s\n" % selector)
                sh(self.a, "git", "add", note)
                sh(self.a, "git", "commit", "-qm", "note " + selector)
                sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
                self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one",
                                  "--evidence", note))
                p = self.part(self.b, "accept", "PT-0001", "--agent", "rev", "--note", note)
                self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
                self.assertIn("is not a row name", p.stderr)
                self.ok(self.part(self.b, "reject", "PT-0001", "--agent", "rev",
                                  "--reason", "substring selector refused"))

    def test_accept_takes_an_emitted_gpu_row_by_its_whole_name(self):
        self.ok(self.accepted("note.md"))
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "accepted")

    def test_reverting_the_row_anchoring_reddens_the_substring_test(self):
        # Substring containment was the round-one hole: with it restored, the
        # one-character selector is accepted and this test goes red.
        script = self.mutated(
            ("        if not ROW_NAME.match(selector):", "        if False:"),
            ("        if not row_emitted(source.stdout, selector):",
             "        if selector not in source.stdout:"))
        note = "bare-s.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::s\n")
        sh(self.a, "git", "add", note)
        sh(self.a, "git", "commit", "-qm", "note s")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", note))
        p = sh(self.a, sys.executable, script, "accept", "PT-0001",
               "--agent", "rev", "--note", note)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_accept_takes_a_gpu_result_for_an_ancestor_commit(self):
        # A commit's content is fixed before its SHA exists, so a recorded result
        # names the revision the battery ran at, which is an ancestor.
        base = sh(self.a, "git", "rev-parse", "HEAD").stdout.strip()
        (Path(self.a) / "evidence/gpu-battery.md").write_text(
            "GPU acceptance battery result\n\nRevision: %s\nbattery: PASS\n" % base)
        note = "result.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- evidence/gpu-battery.md\n")
        sh(self.a, "git", "add", ".")
        sh(self.a, "git", "commit", "-qm", "battery record")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        self.ok(self.accepted(note))
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "accepted")

    def test_accept_refuses_a_gpu_result_for_a_non_ancestor_commit(self):
        tree = sh(self.a, "git", "mktree").stdout.strip()
        strays = sh(self.a, "git", "commit-tree", tree, "-m", "unrelated root")
        stray = strays.stdout.strip()
        self.assertEqual(strays.returncode, 0, strays.stderr)
        sh(self.a, "git", "update-ref", "refs/heads/stray", stray)
        sh(self.a, "git", "push", "-q", "origin", "refs/heads/stray")
        sh(self.b, "git", "fetch", "-q", "origin")
        (Path(self.a) / "evidence/gpu-battery.md").write_text(
            "battery result\n\nRevision: %s\nbattery: PASS\n" % stray)
        note = "stray.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- evidence/gpu-battery.md\n")
        sh(self.a, "git", "add", ".")
        sh(self.a, "git", "commit", "-qm", "stray record")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        p = self.accepted(note)
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("is not an ancestor of the accepted commit", p.stderr)
        self.assertIn(stray[:12], p.stderr)

    def test_reverting_the_ancestor_check_reddens_its_negative(self):
        script = self.mutated(
            ('            if ledger.git("merge-base", "--is-ancestor", sha, commit, ok=False).returncode:',
             "            if False:"))
        tree = sh(self.a, "git", "mktree").stdout.strip()
        stray = sh(self.a, "git", "commit-tree", tree, "-m", "unrelated root").stdout.strip()
        sh(self.a, "git", "update-ref", "refs/heads/stray", stray)
        sh(self.a, "git", "push", "-q", "origin", "refs/heads/stray")
        sh(self.b, "git", "fetch", "-q", "origin")
        (Path(self.a) / "evidence/gpu-battery.md").write_text(
            "battery result\n\nRevision: %s\nbattery: PASS\n" % stray)
        note = "stray.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- evidence/gpu-battery.md\n")
        sh(self.a, "git", "add", ".")
        sh(self.a, "git", "commit", "-qm", "stray record")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", note))
        p = sh(self.a, sys.executable, script, "accept", "PT-0001",
               "--agent", "rev", "--note", note)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_accept_takes_a_dynamic_fixture_row_the_runner_lists(self):
        note = "fixture-row.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::fixtures.cuda.bigram\n")
        sh(self.a, "git", "add", note)
        sh(self.a, "git", "commit", "-qm", "note fixture row")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        self.ok(self.accepted(note))
        state = json.loads(self.part(self.a, "status", "PT-0001", "--json").stdout)
        self.assertEqual(state["state"], "accepted")

    def test_accept_refuses_a_malformed_section_line_without_a_traceback(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        for label, body in (("fence", "```"), ("rule", "---"), ("bullet", "-")):
            with self.subTest(label=label):
                note = "malformed-%s.md" % label
                (Path(self.a) / note).write_text(
                    "PASS\n\nTests executed:\n%s\n" % body)
                sh(self.a, "git", "add", note)
                sh(self.a, "git", "commit", "-qm", "note " + label)
                sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
                self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one",
                                  "--evidence", note))
                p = self.part(self.b, "accept", "PT-0001", "--agent", "rev", "--note", note)
                self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
                self.assertIn("refused: PT-0001", p.stderr)
                self.assertIn("is not a test file", p.stderr)
                self.assertNotIn("Traceback", p.stderr)
                self.ok(self.part(self.b, "reject", "PT-0001", "--agent", "rev",
                                  "--reason", "malformed section line"))

    def test_accept_refuses_a_family_leaf_the_runner_does_not_list(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        for leaf in ("PASS", "the"):
            with self.subTest(leaf=leaf):
                note = "leaf-%s.md" % leaf
                (Path(self.a) / note).write_text(
                    "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
                    "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::fixtures.cuda.%s\n" % leaf)
                sh(self.a, "git", "add", note)
                sh(self.a, "git", "commit", "-qm", "note leaf " + leaf)
                sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
                self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one",
                                  "--evidence", note))
                p = self.part(self.b, "accept", "PT-0001", "--agent", "rev", "--note", note)
                self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
                self.assertIn("fixtures.cuda.%s" % leaf, p.stderr)
                self.ok(self.part(self.b, "reject", "PT-0001", "--agent", "rev",
                                  "--reason", "leaf not in the runner list"))

    def test_accept_refuses_a_family_whose_list_cannot_be_parsed(self):
        note = "cells.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- scripts/run-gpu-workload.sh::cells.alpha\n")
        sh(self.a, "git", "add", note)
        sh(self.a, "git", "commit", "-qm", "note cell")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        p = self.accepted(note)
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("cells.alpha", p.stderr)

    def test_restoring_word_matching_reddens_the_family_refusals(self):
        script = self.mutated(
            ("    leaves = family_list(text, family)\n    return leaves is not None and leaf in leaves",
             "    return re.search(r\"(?<![\\w.-])%s(?![\\w.-])\" % re.escape(leaf), text) is not None"))
        note = "leaf-PASS.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::fixtures.cuda.PASS\n")
        sh(self.a, "git", "add", note)
        sh(self.a, "git", "commit", "-qm", "note leaf PASS")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", note))
        p = sh(self.a, sys.executable, script, "accept", "PT-0001",
               "--agent", "rev", "--note", note)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_accept_refuses_a_dynamic_fixture_row_the_runner_lists_nowhere(self):
        note = "fixture-unlisted.md"
        (Path(self.a) / note).write_text(
            "PASS\n\nTests executed:\n- tests/test_fixture.py\n"
            "\nGPU tests executed:\n- scripts/run-gpu-tests.sh::fixtures.cuda.unlisted\n")
        sh(self.a, "git", "add", note)
        sh(self.a, "git", "commit", "-qm", "note unlisted fixture")
        sh(self.a, "git", "push", "-q", "origin", "HEAD:main")
        p = self.accepted(note)
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("fixtures.cuda.unlisted", p.stderr)

    def test_accept_refuses_a_gpu_result_for_another_commit(self):
        p = self.accepted("othercommit.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("which is not a commit in this repository", p.stderr)

    def test_dropping_the_gpu_entry_rule_reddens_its_negative_test(self):
        # With only the entry classification disabled, the CPU file passes the
        # GPU leg, so the refusal measures that rule and not a larger proxy.
        script = self.mutated(
            ("(?:sh|md|json|txt)", "(?:py|rs|sh|md|json|txt)"),
            ("            if gpu:\n                error = gpu_entry_error(",
             "            if False:\n                error = gpu_entry_error("))
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", "cpu.md"))
        p = sh(self.a, sys.executable, script, "accept", "PT-0001",
               "--agent", "rev", "--note", "cpu.md")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_accept_refuses_a_selector_absent_from_its_file(self):
        p = self.accepted("selectorless.md")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("Fixture.test_not_here", p.stderr)

    def test_there_is_no_bypass_switch(self):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", "bare.md"))
        p = self.part(self.a, "accept", "PT-0001", "--agent", "rev", "--note", "bare.md",
                      "--skip-evidence")
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)

    def mutated(self, *edits):
        """A copy of the gate with enforcement fragments changed, per test."""
        source = (ROOT / "scripts" / "slice_partitions.py").read_text()
        for old, new in edits:
            self.assertIn(old, source)
            source = source.replace(old, new, 1)
            self.assertNotIn(old, source)
        scripts = Path(self.a) / "scripts"
        for script in (ROOT / "scripts").glob("*.py"):
            (scripts / script.name).write_text(script.read_text())
        mutated = scripts / "slice_partitions.py"
        mutated.write_text(source)
        return str(mutated)

    def test_removing_the_enforcement_reddens_the_negative_tests(self):
        # With the whole block removed the bare record is accepted, so the
        # refusals measure this enforcement and not a larger proxy.
        script = self.mutated((self.ENFORCEMENT, ""))
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", "bare.md"))
        p = sh(self.a, sys.executable, script, "accept", "PT-0001",
               "--agent", "rev", "--note", "bare.md")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_dropping_the_gpu_leg_reddens_its_negative_test(self):
        # The same check-only record, with the loop narrowed to the check-path
        # leg: the GPU refusal is what the negative test measures.
        gpu_only = self.ENFORCEMENT.replace("(False, True)", "(False,)")
        script = self.mutated((self.ENFORCEMENT, gpu_only))
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one",
                          "--evidence", "checkonly.md"))
        p = sh(self.a, sys.executable, script, "accept", "PT-0001",
               "--agent", "rev", "--note", "checkonly.md")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def accepted(self, note="note.md"):
        self.ok(self.part(self.a, "claim", "PT-0001", "--agent", "one"))
        self.ok(self.part(self.a, "submit", "PT-0001", "--agent", "one", "--evidence", note))
        return self.part(self.b, "accept", "PT-0001", "--agent", "rev", "--note", note)

    def test_no_registry_is_not_run(self):
        self.assertEqual(self.ledger(self.a, "--registry-ref", "nope", "check").returncode, 3)


class EvidenceBoundary(unittest.TestCase):
    """The rule never reds an acceptance made before it landed."""

    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location(
            "slice_partitions", ROOT / "scripts" / "slice_partitions.py")
        cls.gate = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.gate)

    def store(self, accept_ts, last=None):
        class Led:
            def fetch(self):
                pass

            def tip(self):
                return "HEAD"

        state = {"state": "accepted", "commit": "0" * 40, "note": "review.md",
                 "evidence": [], "last": last or accept_ts}
        store = types.SimpleNamespace(led=Led())

        def meta():
            return {"SL-0001": {}}, {"PT-0001": {"slice": "SL-0001"}}, {}

        def all_states(tip, reg, parts):
            return {}, {"PT-0001": dict(state)}

        def v2_events(tip, pt):
            return [{"type": "claim", "ts": "2026-12-30T00:00:00Z"},
                    {"type": "accept", "ts": accept_ts}]

        store.meta, store.all_states, store.v2_events = meta, all_states, v2_events
        return store

    def test_a_malformed_section_reports_a_finding_instead_of_crashing(self):
        class Blob:
            returncode = 0

            def __init__(self, text):
                self.stdout = text

        blobs = {"0" * 40 + ":review.md": "Tests executed:\n---\n"}
        real = self.gate.ledger.git
        self.gate.ledger.git = lambda *a, **k: Blob(blobs.get(a[1], ""))
        try:
            found = self.gate.evidence_findings(self.store(self.gate.EVIDENCE_RULE_FROM))
        finally:
            self.gate.ledger.git = real
        self.assertTrue(found)
        self.assertIn("is not a test file", found[0])

    def test_entries_are_read_from_the_named_section(self):
        text = ("PASS\n\nTests executed:\n"
                "- `tests/a.py::K.test_one`\n- tests/b.rs\n\nPassed 12.\n")
        self.assertEqual(self.gate.evidence_entries(text),
                         ["tests/a.py::K.test_one", "tests/b.rs"])
        self.assertEqual(self.gate.evidence_entries("PASS\n"), [])

    def test_adjacent_headings_terminate_the_section(self):
        # The documented contract allows a plain-text heading with no blank line.
        text = ("Tests executed:\n- tests/a.py\nGPU tests executed:\n"
                "- scripts/run-gpu-tests.sh::rows.request-id-join\n")
        self.assertEqual(self.gate.evidence_entries(text), ["tests/a.py"])
        self.assertEqual(self.gate.evidence_entries(text, self.gate.GPU_SECTION),
                         ["scripts/run-gpu-tests.sh::rows.request-id-join"])

    def test_an_earlier_acceptance_is_grandfathered(self):
        self.assertEqual(self.gate.evidence_findings(self.store("2026-12-31T23:03:59Z",
                                                               last="2027-06-01T00:00:00Z")), [])

    def test_an_acceptance_from_the_rule_onward_is_reported(self):
        found = self.gate.evidence_findings(self.store(self.gate.EVIDENCE_RULE_FROM))
        self.assertEqual(len(found), 2, found)
        self.assertIn("Tests executed", found[0])
        self.assertIn("GPU tests executed", found[1])
        self.assertIn("test-evidence-discipline-05", found[1])


if __name__ == "__main__":
    unittest.main()
