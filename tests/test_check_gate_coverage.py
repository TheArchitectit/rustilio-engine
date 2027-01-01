# completion audit wiring (2027-01-01): requirements this file proves.
# spec: product-evidence-19, product-evidence-05, product-evidence-15
#   product-evidence-19 - the coverage table names exactly the tracked gate inputs
#   product-evidence-05 - a gate that cannot run carries a blocker and an owner
#   product-evidence-15 - the definition of done counts the tracked gate inputs only

"""spec: product-evidence-19

The gate coverage check refuses every kind of mismatch, and reports
NOT_RUN rather than a pass when it cannot read its inputs.
"""
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "check-gate-coverage.py"
SPEC = importlib.util.spec_from_file_location("check_gate_coverage", SCRIPT)
gate_coverage = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(gate_coverage)

SUITE = ["alpha", "beta", "gamma"]
RUNNER = "#!/usr/bin/env bash\nGATE_IDS+=(delta)\nif true; then\n    GATE_IDS+=(delta)\nfi\n"


class CheckGateCoverage(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "suite.json").write_text(json.dumps({"gates": [{"id": g} for g in SUITE]}))
        (self.root / "runner.sh").write_text(RUNNER)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, entries):
        (self.root / "coverage.json").write_text(json.dumps({"entries": entries}))

    def run_check(self):
        coverage = json.loads((self.root / "coverage.json").read_text())
        return gate_coverage.check(coverage, self.root / "suite.json", self.root / "runner.sh")

    def test_a_matching_table_passes(self):
        self.write(
            [{"id": g, "form": "tree", "status": "runs"} for g in SUITE + ["delta"]]
        )
        rc, problems = self.run_check()
        self.assertEqual((rc, problems), (0, []))

    def test_a_gate_without_an_entry_is_refused(self):
        self.write([{"id": g, "form": "tree", "status": "runs"} for g in ["alpha", "gamma", "delta"]])
        rc, problems = self.run_check()
        self.assertEqual(rc, 1)
        self.assertTrue(any("beta" in p and "no entry" in p for p in problems), problems)

    def test_an_entry_for_a_gate_the_runner_cannot_select_is_refused(self):
        self.write(
            [{"id": g, "form": "tree", "status": "runs"} for g in SUITE + ["delta", "extra"]]
        )
        rc, problems = self.run_check()
        self.assertEqual(rc, 1)
        self.assertTrue(any("extra" in p for p in problems), problems)

    def test_a_repeated_id_is_refused(self):
        self.write(
            [{"id": g, "form": "tree", "status": "runs"} for g in SUITE + ["delta", "delta"]]
        )
        rc, problems = self.run_check()
        self.assertEqual(rc, 1)
        self.assertTrue(any("repeats" in p for p in problems), problems)

    def test_a_gate_that_cannot_run_needs_a_blocker_and_an_owner(self):
        base = [{"id": g, "form": "tree", "status": "runs"} for g in ["alpha", "beta", "gamma", "delta"]]
        self.write(base)
        self.assertEqual(self.run_check()[0], 0)
        # An entry that cannot run, with no blocker and no owner.
        self.write(
            [{"id": "gamma", "form": "tree", "status": "runtime_not_run"}]
            + [{"id": g, "form": "tree", "status": "runs"} for g in ["alpha", "beta", "delta"]]
        )
        rc, problems = self.run_check()
        self.assertEqual(rc, 1)
        self.assertTrue(any("gamma" in p and "blocker" in p for p in problems), problems)
        self.assertTrue(any("gamma" in p and "owner" in p for p in problems), problems)

    def test_the_same_gate_with_a_blocker_and_an_owner_passes(self):
        self.write(
            [
                {"id": "alpha", "form": "tree", "status": "runs"},
                {"id": "beta", "form": "tree", "status": "runs"},
                {
                    "id": "gamma",
                    "form": "tree",
                    "status": "runtime_not_run",
                    "blocker": "no input on this host",
                    "owner": "@repository-maintainer",
                },
                {"id": "delta", "form": "tree", "status": "runs"},
            ]
        )
        self.assertEqual(self.run_check(), (0, []))

    def test_an_entry_missing_a_required_field_is_refused(self):
        self.write(
            [{"id": g, "status": "runs"} for g in SUITE + ["delta"]]
        )
        rc, problems = self.run_check()
        self.assertEqual(rc, 1)
        self.assertTrue(any("form" in p for p in problems), problems)

    def test_an_unreadable_suite_raises_not_run_at_the_read_boundary(self):
        self.write([{"id": g, "form": "tree", "status": "runs"} for g in SUITE + ["delta"]])
        (self.root / "suite.json").unlink()
        with self.assertRaises(OSError):
            self.run_check()

    def test_the_command_fails_when_the_coverage_file_is_missing(self):
        self.write([{"id": g, "form": "tree", "status": "runs"} for g in SUITE + ["delta"]])
        (self.root / "coverage.json").unlink()
        rc = gate_coverage.main(
            [
                "--coverage",
                str(self.root / "coverage.json"),
                "--suite",
                str(self.root / "suite.json"),
                "--runner",
                str(self.root / "runner.sh"),
            ]
        )
        self.assertEqual(rc, 1)

    def test_the_command_fails_on_a_malformed_coverage_file(self):
        (self.root / "coverage.json").write_text("{not json")
        rc = gate_coverage.main(
            [
                "--coverage",
                str(self.root / "coverage.json"),
                "--suite",
                str(self.root / "suite.json"),
                "--runner",
                str(self.root / "runner.sh"),
            ]
        )
        self.assertEqual(rc, 1)

    def test_the_command_reports_not_run_when_an_input_is_missing(self):
        # A well-formed table, so the failure comes from the missing suite
        # file and not from the table being read first.
        self.write([{"id": g, "form": "tree", "status": "runs"} for g in SUITE + ["delta"]])
        rc = gate_coverage.main(
            [
                "--coverage",
                str(self.root / "coverage.json"),
                "--suite",
                str(self.root / "absent.json"),
                "--runner",
                str(self.root / "runner.sh"),
            ]
        )
        self.assertEqual(rc, 2)


if __name__ == "__main__":
    unittest.main()
