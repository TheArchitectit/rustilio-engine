"""spec: evidence-order-01

The push-before-check gate refuses local-only work and passes a pushed commit.
"""
import importlib.util
import subprocess
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "check-pushed.py"
SPEC = importlib.util.spec_from_file_location("check_pushed", SCRIPT)
check_pushed = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(check_pushed)


def run(root, *args):
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True)


class CheckPushed(unittest.TestCase):
    def setUp(self):
        import tempfile
        self.base = Path(tempfile.mkdtemp())
        run(self.base, "init", "-q", "--bare")
        self.clone = self.base / "clone"
        run(self.base, "clone", "-q", str(self.base), str(self.clone))
        run(self.clone, "config", "user.email", "t@example.invalid")
        run(self.clone, "config", "user.name", "t")
        (self.clone / "f").write_text("1\n")
        run(self.clone, "add", "f")
        run(self.clone, "commit", "-q", "-m", "one")

    def test_an_unpushed_commit_is_refused(self):
        # No upstream at all: the commit exists nowhere else.
        rc = check_pushed.main(["--repo", str(self.clone)])
        self.assertEqual(rc, 1)
        # Push, then the same commit passes.
        run(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        run(self.clone, "branch", "--set-upstream-to=origin/main", "-q")
        rc = check_pushed.main(["--repo", str(self.clone)])
        self.assertEqual(rc, 0)

    def test_a_local_change_is_refused(self):
        run(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        run(self.clone, "branch", "--set-upstream-to=origin/main", "-q")
        (self.clone / "f").write_text("2\n")
        rc = check_pushed.main(["--repo", str(self.clone)])
        self.assertEqual(rc, 1)

    def test_an_untracked_file_is_refused(self):
        run(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        run(self.clone, "branch", "--set-upstream-to=origin/main", "-q")
        (self.clone / "new").write_text("x\n")
        rc = check_pushed.main(["--repo", str(self.clone)])
        self.assertEqual(rc, 1)

    def test_a_branch_ahead_of_its_remote_is_refused(self):
        run(self.clone, "push", "-q", "origin", "HEAD:refs/heads/main")
        run(self.clone, "branch", "--set-upstream-to=origin/main", "-q")
        (self.clone / "f").write_text("3\n")
        run(self.clone, "commit", "-q", "-am", "two")
        rc = check_pushed.main(["--repo", str(self.clone)])
        self.assertEqual(rc, 1)


if __name__ == "__main__":
    unittest.main()
