#!/usr/bin/env python3
"""Unit tests for scripts/claim-set.sh and scripts/claims-status.py."""
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLAIM_SH = ROOT / "scripts" / "claim-set.sh"
STATUS_PY = ROOT / "scripts" / "claims-status.py"
SYNC_PY = ROOT / "scripts" / "check-openspec-sync.py"


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _git(cwd: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", str(cwd), *args],
        capture_output=True,
        text=True,
        check=True,
    )


def init_collab_repo(tmp: Path) -> tuple[Path, Path]:
    """Create a bare origin and a working clone containing minimal openspec maps."""
    bare = tmp / "origin.git"
    bare.mkdir()
    _git(bare, "init", "--bare", "-b", "research/alternate-driver-support")

    work = tmp / "repo"
    _git(tmp, "clone", str(bare), str(work))
    _git(work, "config", "user.name", "Test User")
    _git(work, "config", "user.email", "test@example.invalid")
    _git(work, "checkout", "-B", "research/alternate-driver-support")

    shutil.copy2(CLAIM_SH, _ensure_parent(work / "scripts" / "claim-set.sh"))
    shutil.copy2(STATUS_PY, _ensure_parent(work / "scripts" / "claims-status.py"))
    shutil.copy2(SYNC_PY, _ensure_parent(work / "scripts" / "check-openspec-sync.py"))

    umb = work / "openspec" / "changes" / "local-inference-2026"
    child = work / "openspec" / "changes" / "product-evidence"
    _write(umb / "sprint-plan.md", "# Sprint plan\n\n| Phase | Goal |\n| --- | --- |\n| P0.1 | Base |\n| P0.2 | Gate |\n")
    _write(umb / "traceability.md", "# Traceability\n\n- `baseline-ledger`\n- `gate-integrity`\n")
    _write(
        umb / "sets.md",
        (
            "# Work sets\n\n"
            "| Set | Phase | Capability | Child change | Brief | Depends on | Exit gate | State | Claim |\n"
            "| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n"
            "| P0.1a | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md) "
            "| [01](../product-evidence/sprints/01.md) | - | Done | complete, audited PASS | PR #5 |\n"
            "| P0.1b | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md) "
            "| [01](../product-evidence/sprints/01.md) | P0.1a | Manifest | proposed, not started | |\n"
            "| P0.2a | P0.2 | `gate-integrity` | [`product-evidence`](../product-evidence/sprint-plan.md) "
            "| [02](../product-evidence/sprints/02.md) | P0.1a | Schema | proposed, not started | |\n"
        ),
    )
    _write(child / "sprint-plan.md", "# Plan\n\n`baseline-ledger` `gate-integrity`\n")
    _write(child / "sprints" / "01.md", "# Brief 1\n")
    _write(child / "sprints" / "02.md", "# Brief 2\n")
    _write(child / "tasks.md", "# Tasks\n\n## P0.1a - pin\n\n- [x] 1.1 Done.\n\n## P0.1b - m\n\n- [ ] 1.2 Open.\n")
    _write(child / "ledger.md", "# Ledger\n")
    _write(child / "reviews" / "p01a.md", "# PASS\n")
    _write(
        work / "openspec" / "claims" / "P0.1a.claim-1.json",
        json.dumps(
            {
                "set": "P0.1a",
                "claim_id": "claim-1",
                "agent": "a1",
                "operator": "op",
                "branch": "work/p01a",
                "base": "research/alternate-driver-support",
                "started_at": "2026-12-27T00:00:00Z",
                "status": "complete",
                "blocker": None,
                "reviewer": "rev",
                "reviewer_note": "openspec/changes/product-evidence/reviews/p01a.md",
                "evidence": ["openspec/changes/product-evidence/ledger.md"],
                "notes": "",
            },
            indent=2,
        )
        + "\n",
    )
    _git(work, "add", ".")
    _git(work, "commit", "-m", "Seed openspec fixture")
    _git(work, "push", "-u", "origin", "research/alternate-driver-support")
    return bare, work


def _ensure_parent(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


class TestClaimsTooling(unittest.TestCase):
    def test_claim_set_updates_sets_md_and_passes_openspec_sync_immediately(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, work = init_collab_repo(Path(tmp))
            res = subprocess.run(
                ["bash", "scripts/claim-set.sh", "P0.2a", "--agent", "sess-1", "--operator", "dev1"],
                cwd=work,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(_git(work, "branch", "--show-current").stdout.strip(), "work/p02a")
            sync_res = subprocess.run(
                [sys.executable, "-B", "scripts/check-openspec-sync.py", "--repo", "."],
                cwd=work,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(sync_res.returncode, 0, sync_res.stderr + sync_res.stdout)
            self.assertIn("openspec-sync OK", sync_res.stdout)

    def test_claim_set_refuses_complete_and_local_duplicate_and_allows_abandoned(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, work = init_collab_repo(Path(tmp))
            complete = subprocess.run(
                ["bash", "scripts/claim-set.sh", "P0.1a", "--agent", "sess-1"],
                cwd=work,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(complete.returncode, 2)
            self.assertIn("already 'complete'", complete.stderr)

            _write(
                work / "openspec" / "claims" / "P0.1b.abandoned.json",
                json.dumps({"set": "P0.1b", "status": "abandoned"}) + "\n",
            )
            reclaim = subprocess.run(
                ["bash", "scripts/claim-set.sh", "P0.1b", "--agent", "sess-2"],
                cwd=work,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(reclaim.returncode, 0, reclaim.stderr)

            dup = subprocess.run(
                ["bash", "scripts/claim-set.sh", "P0.1b", "--agent", "sess-3"],
                cwd=work,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(dup.returncode, 2)

    def test_remote_work_branch_claim_visible_in_status_and_blocks_second_agent(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_p = Path(tmp)
            bare, agent1 = init_collab_repo(tmp_p)
            res = subprocess.run(
                ["bash", "scripts/claim-set.sh", "P0.2a", "--agent", "agent-1", "--slug", "p02a-a1"],
                cwd=agent1,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            _git(agent1, "add", ".")
            _git(agent1, "commit", "-m", "Claim P0.2a")
            _git(agent1, "push", "-u", "origin", "work/p02a-a1")

            agent2 = tmp_p / "agent2"
            _git(tmp_p, "clone", str(bare), str(agent2))
            _git(agent2, "checkout", "research/alternate-driver-support")

            status = subprocess.run(
                [sys.executable, "-B", "scripts/claims-status.py", "--repo", str(agent2), "--json"],
                capture_output=True,
                text=True,
                check=True,
            )
            records = json.loads(status.stdout)
            p02a = [r for r in records if r.get("set") == "P0.2a"]
            self.assertEqual(len(p02a), 1)
            self.assertEqual(p02a[0]["source"], "remote (origin/work/p02a-a1)")

            local_only = subprocess.run(
                [sys.executable, "-B", "scripts/claims-status.py", "--repo", str(agent2), "--local-only", "--json"],
                capture_output=True,
                text=True,
                check=True,
            )
            self.assertEqual([r for r in json.loads(local_only.stdout) if r.get("set") == "P0.2a"], [])

            blocked = subprocess.run(
                ["bash", "scripts/claim-set.sh", "P0.2a", "--agent", "agent-2"],
                cwd=agent2,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(blocked.returncode, 2)
            self.assertIn("origin/work/p02a-a1", blocked.stderr)

    def test_claims_status_handles_non_dict_json_without_crashing(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, work = init_collab_repo(Path(tmp))
            _write(work / "openspec" / "claims" / "broken.json", "[1, 2, 3]\n")
            res = subprocess.run(
                [sys.executable, "-B", "scripts/claims-status.py", "--repo", str(work)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0)
            self.assertIn("INVALID", res.stdout)
            self.assertIn("unknown status", res.stderr)


if __name__ == "__main__":
    unittest.main()
