#!/usr/bin/env python3
"""Unit tests for scripts/check-openspec-sync.py using isolated temp fixtures."""
import importlib.util
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "check-openspec-sync.py"
_SPEC = importlib.util.spec_from_file_location("check_openspec_sync", SCRIPT)
sync = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(sync)


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _write_json(path: Path, payload: object) -> None:
    _write(path, json.dumps(payload, indent=2) + "\n")


def build_valid_repo(root: Path) -> None:
    """Create a minimal valid openspec tree with one complete and one proposed set."""
    umb = root / "openspec" / "changes" / "local-inference-2026"
    child = root / "openspec" / "changes" / "product-evidence"
    _write(
        umb / "sprint-plan.md",
        "# Sprint plan\n\n| Phase | Goal |\n| --- | --- |\n| P0.1 | Baseline |\n",
    )
    _write(
        umb / "traceability.md",
        "# Traceability\n\n- `baseline-ledger` -> P0.1a\n",
    )
    _write(
        umb / "sets.md",
        (
            "# Work sets\n\n"
            "| Set | Phase | Capability | Child change | Brief | Depends on | Exit gate | State | Claim |\n"
            "| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n"
            "| P0.1a | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md#route) "
            "| [01 baseline](../product-evidence/sprints/01-baseline.md) | - | Reviewed | complete, audited PASS | PR #5 |\n"
            "| P0.1b | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md) "
            "| [01 baseline](../product-evidence/sprints/01-baseline.md) | P0.1a | Manifest | proposed, not started | |\n"
        ),
    )
    _write(child / "sprint-plan.md", "# Product evidence\n\n`baseline-ledger`\n")
    _write(child / "sprints" / "01-baseline.md", "# Brief\n")
    _write(
        child / "tasks.md",
        (
            "# Tasks\n\n"
            "## P0.1a - pin and provenance\n\n"
            "- [x] 1.1 Create ledger.\n\n"
            "## P0.1b - manifest\n\n"
            "- [ ] 1.2 Create manifest.\n"
        ),
    )
    _write(child / "ledger.md", "# Ledger\n")
    _write(child / "reviews" / "2026-12-27-p01a.md", "# Audit PASS\n")
    _write_json(
        root / "openspec" / "claims" / "P0.1a.claim-20261227T000000Z.json",
        {
            "set": "P0.1a",
            "claim_id": "claim-20261227T000000Z",
            "agent": "session-a",
            "operator": "tester",
            "branch": "work/p01a",
            "base": "main",
            "started_at": "2026-12-27T00:00:00Z",
            "status": "complete",
            "blocker": None,
            "reviewer": "audit-a",
            "reviewer_note": "openspec/changes/product-evidence/reviews/2026-12-27-p01a.md",
            "evidence": ["openspec/changes/product-evidence/ledger.md"],
        },
    )
    _write_json(
        root / "openspec" / "claims" / "TEMPLATE.json.example",
        {"set": "IGNORED", "status": "invalid"},
    )


class TestOpenspecSync(unittest.TestCase):
    def test_missing_maps_returns_not_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            rc, findings, report = sync.check_repo(Path(tmp), SCRIPT)
            self.assertEqual(rc, 3)
            self.assertEqual(findings, [])
            self.assertIn("gate-report: openspec-sync NOT_RUN", report)

    def test_empty_sets_table_returns_not_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            umb = root / "openspec" / "changes" / "local-inference-2026"
            _write(umb / "sets.md", "# Empty\n")
            _write(umb / "sprint-plan.md", "# Plan\n")
            _write(umb / "traceability.md", "# Trace\n")
            rc, findings, report = sync.check_repo(root, SCRIPT)
            self.assertEqual(rc, 3)
            self.assertEqual(findings, [])
            self.assertIn("sets.md has no claimable rows", report)

    def test_valid_repo_passes_and_digest_is_clone_path_independent(self):
        with tempfile.TemporaryDirectory() as tmp1, tempfile.TemporaryDirectory() as tmp2:
            r1 = Path(tmp1) / "alpha-clone"
            r2 = Path(tmp2) / "nested" / "beta-clone"
            build_valid_repo(r1)
            build_valid_repo(r2)
            rc1, f1, rep1 = sync.check_repo(r1, SCRIPT)
            rc2, f2, rep2 = sync.check_repo(r2, SCRIPT)
            self.assertEqual((rc1, f1), (0, []))
            self.assertEqual((rc2, f2), (0, []))
            self.assertEqual(rep1, rep2)
            self.assertIn("gate-report: openspec-sync OK", rep1)

    def test_cli_subprocess_ok_and_fail_and_not_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            not_run = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), "--repo", str(root)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(not_run.returncode, 3)
            self.assertIn("NOT_RUN", not_run.stdout)

            build_valid_repo(root)
            ok = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), "--repo", str(root)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(ok.returncode, 0, ok.stderr)
            self.assertIn("OK", ok.stdout)

            (root / "openspec" / "changes" / "product-evidence" / "ledger.md").unlink()
            bad = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), "--repo", str(root)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(bad.returncode, 1)
            self.assertIn("FAIL", bad.stdout)
            self.assertIn("evidence target missing", bad.stderr)

    def test_malformed_and_non_object_claim_json_do_not_crash(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build_valid_repo(root)
            _write(root / "openspec" / "claims" / "bad-syntax.json", "{not json")
            _write(root / "openspec" / "claims" / "bad-list.json", "[1, 2, 3]\n")
            rc, findings, _ = sync.check_repo(root, SCRIPT)
            self.assertEqual(rc, 1)
            joined = "\n".join(findings)
            self.assertIn("bad-syntax.json: unreadable", joined)
            self.assertIn("bad-list.json: expected a JSON object", joined)

    def test_duplicate_live_and_complete_plus_live_claims_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build_valid_repo(root)
            _write_json(
                root / "openspec" / "claims" / "P0.1a.extra.json",
                {
                    "set": "P0.1a",
                    "branch": "work/p01a-dup",
                    "base": "main",
                    "started_at": "2026-12-27T01:00:00Z",
                    "status": "claimed",
                },
            )
            _write_json(
                root / "openspec" / "claims" / "P0.1b.one.json",
                {
                    "set": "P0.1b",
                    "branch": "work/p01b-1",
                    "base": "main",
                    "started_at": "2026-12-27T01:00:00Z",
                    "status": "claimed",
                },
            )
            _write_json(
                root / "openspec" / "claims" / "P0.1b.two.json",
                {
                    "set": "P0.1b",
                    "branch": "work/p01b-2",
                    "base": "main",
                    "started_at": "2026-12-27T02:00:00Z",
                    "status": "in_progress",
                },
            )
            rc, findings, _ = sync.check_repo(root, SCRIPT)
            self.assertEqual(rc, 1)
            joined = "\n".join(findings)
            self.assertIn("set P0.1a: multiple active claims", joined)
            self.assertIn("set P0.1b: two live claims", joined)

    def test_complete_claim_requires_existing_in_repo_artifacts_and_checked_tasks(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build_valid_repo(root)
            outside = Path(tmp) / "outside.md"
            _write(outside, "escape")
            claim_path = root / "openspec" / "claims" / "P0.1a.claim-20261227T000000Z.json"
            data = json.loads(claim_path.read_text(encoding="utf-8"))
            data["reviewer_note"] = "../outside.md"
            data["evidence"] = ["openspec/changes/product-evidence/missing.md"]
            _write_json(claim_path, data)
            _write(
                root / "openspec" / "changes" / "product-evidence" / "tasks.md",
                "# Tasks\n\n## P0.1a - pin\n\n- [ ] 1.1 Unchecked.\n",
            )
            rc, findings, _ = sync.check_repo(root, SCRIPT)
            self.assertEqual(rc, 1)
            joined = "\n".join(findings)
            self.assertIn("reviewer_note target missing or outside repo", joined)
            self.assertIn("evidence target missing or outside repo", joined)
            self.assertIn("1 unchecked task(s) for complete set P0.1a", joined)

    def test_blocked_and_live_claims_enforce_required_fields_and_state_match(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build_valid_repo(root)
            _write_json(
                root / "openspec" / "claims" / "P0.1b.claim.json",
                {
                    "set": "P0.1b",
                    "branch": " ",
                    "base": "main",
                    "started_at": "",
                    "status": "blocked",
                    "blocker": "   ",
                },
            )
            rc, findings, _ = sync.check_repo(root, SCRIPT)
            self.assertEqual(rc, 1)
            joined = "\n".join(findings)
            self.assertIn("live claim lacks branch", joined)
            self.assertIn("live claim lacks started_at", joined)
            self.assertIn("blocked without a named blocker", joined)
            self.assertIn("state 'proposed' but the claim is 'blocked'", joined)

    def test_missing_tasks_file_and_link_traversal_and_missing_phase_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build_valid_repo(root)
            (root / "openspec" / "changes" / "product-evidence" / "tasks.md").unlink()
            sets_path = root / "openspec" / "changes" / "local-inference-2026" / "sets.md"
            text = sets_path.read_text(encoding="utf-8")
            text = text.replace("| P0.1b | P0.1 |", "| P0.1b | P9.9 |")
            text = text.replace(
                "[01 baseline](../product-evidence/sprints/01-baseline.md)",
                "[escape](../../../../../../etc/hosts)",
                1,
            )
            _write(sets_path, text)
            rc, findings, _ = sync.check_repo(root, SCRIPT)
            self.assertEqual(rc, 1)
            joined = "\n".join(findings)
            self.assertIn("change tasks.md missing", joined)
            self.assertIn("brief link target missing or outside repo", joined)
            self.assertIn("phase 'P9.9' is not in sprint-plan.md", joined)

    def test_abandoned_claim_does_not_conflict_with_proposed_state(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build_valid_repo(root)
            _write_json(
                root / "openspec" / "claims" / "P0.1b.old.json",
                {"set": "P0.1b", "status": "abandoned"},
            )
            rc, findings, _ = sync.check_repo(root, SCRIPT)
            self.assertEqual((rc, findings), (0, []))

    def test_ci_and_local_gate_tolerate_not_run_exit_3(self):
        local = (ROOT / "scripts" / "check-local.sh").read_text(encoding="utf-8")
        self.assertRegex(local, re.compile(r"check-openspec-sync\.py.*-ne 3", re.S))
        gates_path = ROOT / ".github" / "workflows" / "gates.yml"
        if gates_path.is_file():
            gates = gates_path.read_text(encoding="utf-8")
            self.assertRegex(gates, re.compile(r"check-openspec-sync\.py.*-ne 3", re.S))


if __name__ == "__main__":
    unittest.main()
