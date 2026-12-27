"""The topology hygiene gate, run as a real process against real git
repositories. Every name and address here is a placeholder."""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GATE = ROOT / "scripts" / "topology_hygiene.py"

RULES = {"version": 1, "rules": [
    {"id": "runner", "type": "literal", "values": ["runner-01"]},
    {"id": "private-net", "type": "cidr", "values": ["192.0.2.0/24", "2001:db8:1234::/48"]},
    {"id": "internal-dns", "type": "dns_suffix", "values": ["corp.example"]},
    {"id": "node", "type": "regex", "values": ["build-node-[0-9]+"], "examples": ["build-node-7"]},
]}


def git(repo, *args):
    env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.com",
               GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.com")
    return subprocess.run(["git", "-C", str(repo), *args], check=True, env=env,
                          capture_output=True, text=True).stdout.strip()


class Gate(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        git(self.repo, "init", "-q")
        self.commit("README.md", "a clean project\n")
        self.rules = self.tmp / "list.json"
        self.rules.write_text(json.dumps(RULES), encoding="utf-8")

    def commit(self, name, text, message="change"):
        (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
        (self.repo / name).write_text(text, encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-qm", message)
        return git(self.repo, "rev-parse", "HEAD")

    def gate(self, *args, denylist="default", repo=None):
        env = {k: v for k, v in os.environ.items()
               if not k.startswith(("TOPOLOGY_", "GATE_REPORT"))}
        cmd = [sys.executable, "-B", str(GATE), "--repo", str(repo or self.repo), *args]
        if denylist:
            cmd += ["--denylist", str(self.rules if denylist == "default" else denylist)]
        return subprocess.run(cmd, capture_output=True, text=True, env=env, cwd=repo or self.repo)

    def test_each_rule_type_fires(self):
        for line, rule in (("runs-on: RUNNER-01", "runner"), ("ssh 192.0.2.10.", "private-net"),
                           ("peer 2001:db8:1234::7 up", "private-net"),
                           ("db01.corp.example", "internal-dns"), ("on build-node-12", "node")):
            with self.subTest(line=line):
                self.commit("notes.md", line + "\n")
                run = self.gate("--tree")
                self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
                self.assertIn(f"rule={rule} notes.md:1", run.stdout)

    def test_near_misses_pass(self):
        self.commit("notes.md", "runner-011\nxrunner-01\n203.0.113.10\n192.0.2.0/24\n"
                    "corp.example.com\nbuild-node-x\n12:30:45\n")
        run = self.gate("--tree")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_values_are_never_printed(self):
        self.commit("logs/runner-01.txt", "192.0.2.9 db.corp.example\n", "on build-node-3")
        run = self.gate("--all")
        self.assertEqual(run.returncode, 1)
        for value in ("runner-01", "192.0.2.9", "db.corp.example", "build-node-3"):
            self.assertNotIn(value, run.stdout + run.stderr)

    # spec: ev-env-01
    def test_host_identifiers_in_content_and_file_names_are_detected_and_redacted(self):
        """A tracked hostname, private address, DNS name or node name fails the
        gate in CONTENT and in the FILE NAME, and no matched value is echoed."""
        host_name = "logs/192.0.2.7_runner-01_build-node-3_db.corp.example"
        self.commit(host_name, "clean body\n")
        self.commit("notes.md", "host db.corp.example is runner-01\n"
                                "addr 192.0.2.7 on build-node-3\n")
        run = self.gate("--tree")
        out = run.stdout + run.stderr
        self.assertEqual(run.returncode, 1, out)
        for rule in ("runner", "private-net", "internal-dns", "node"):
            with self.subTest(rule=rule, where="file name"):
                self.assertRegex(out, rf"rule={re.escape(rule)} .*\(name\)")
            with self.subTest(rule=rule, where="content"):
                self.assertRegex(out, rf"rule={re.escape(rule)} notes\.md:\d+")
        # Redaction: the gate names the rule and the line, never the value.
        for value in ("192.0.2.7", "runner-01", "build-node-3", "db.corp.example"):
            self.assertNotIn(value, out)

    # spec: ev-env-01
    def test_local_infra_drop_is_ignored_and_not_scanned(self):
        """The local `infra-info/` drop is excluded by a TRACKED ignore rule and
        its contents are never scanned or quoted into the report."""
        self.commit(".gitignore", "infra-info/\n")
        drop = self.repo / "infra-info" / "hosts.md"
        drop.parent.mkdir()
        drop.write_text("host db.corp.example addr 192.0.2.7 runner-01 build-node-3\n",
                        encoding="utf-8")
        self.assertEqual(git(self.repo, "check-ignore", "infra-info/hosts.md"),
                         "infra-info/hosts.md")
        self.assertEqual(git(self.repo, "ls-files"), ".gitignore\nREADME.md")
        run = self.gate("--tree")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("OK: no deny-list matches", run.stdout)
        for value in ("db.corp.example", "192.0.2.7", "runner-01", "build-node-3"):
            self.assertNotIn(value, run.stdout + run.stderr)

    def test_history_keeps_what_the_tree_dropped(self):
        base = git(self.repo, "rev-parse", "HEAD")
        self.commit("n.md", "runner-01\n")
        self.commit("n.md", "scrubbed\n")
        self.assertEqual(self.gate("--tree").returncode, 0)
        self.assertEqual(self.gate("--range", f"{base}..HEAD").returncode, 1)
        self.assertEqual(self.gate("--all").returncode, 1)

    def test_tag_and_commit_messages(self):
        git(self.repo, "tag", "-a", "v1", "-m", "cut on runner-01")
        self.assertIn("[annotated tag]", self.gate("--all").stdout)
        message = self.tmp / "MSG"
        message.write_text("deploy to db.corp.example\n", encoding="utf-8")
        self.assertEqual(self.gate("--message-file", str(message)).returncode, 1)

    def test_fails_closed(self):
        self.assertEqual(self.gate("--tree", denylist=None).returncode, 2)
        self.assertEqual(self.gate("--staged").returncode, 3)
        bad = self.tmp / "bad.json"
        bad.write_text(json.dumps({"version": 1, "rules": []}), encoding="utf-8")
        self.assertEqual(self.gate("--tree", denylist=bad).returncode, 2)

    def test_allowlist_needs_reason_and_exact_path(self):
        self.commit("net.md", "192.0.2.1\n")
        allow = self.repo / ".guardrails" / "topology-allowlist.json"
        allow.parent.mkdir()
        entry = {"rule": "private-net", "path": "net.md", "reason": "textbook address"}
        for change, code in (({}, 0), ({"path": "other.md"}, 1), ({"reason": " "}, 2)):
            allow.write_text(json.dumps({"entries": [dict(entry, **change)]}), encoding="utf-8")
            self.assertEqual(self.gate("--tree").returncode, code)

    def test_documented_sample_list_is_valid(self):
        guide = (ROOT / "docs" / "TOPOLOGY-HYGIENE.md").read_text(encoding="utf-8")
        sample = self.tmp / "sample.json"
        sample.write_text(re.search(r"```json\n(\{\n.*?\n\})\n```", guide, re.S).group(1),
                          encoding="utf-8")
        run = self.gate("--check-config", denylist=sample)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_self_test_passes(self):
        run = subprocess.run([sys.executable, "-B", str(GATE), "--self-test"],
                             capture_output=True, text=True)
        self.assertEqual(run.returncode, 0)
        self.assertIn("4/4", run.stdout)


if __name__ == "__main__":
    unittest.main()
