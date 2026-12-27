# spec: gate-wire-01, gate-wire-02, gate-wire-03
"""The AIGGP gate suite's wiring and its uniform report contract, run as a
real process (gate-wire-02, gate-wire-03), plus the CI/local wiring half
(gate-wire-01).

The run below has no framework checkout, so every gate must terminate
`NOT_RUN` with the absent item named -- never a silent drop, never green.
Placeholder paths only; nothing here needs cargo or a GPU.
"""
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "run-aiggp-gates.sh"
SUITE = ROOT / ".devgate" / ".guardrails" / "openspec-gate-suite.json"

REPORT = re.compile(r"^gate-report: (\S+) (OK|FAIL|NOT_RUN) — (\d+) checked; (.+)$")
REASON = re.compile(
    r"^(?P<surfaces>.+) \(subject sha256:[^(),]+, standard sha256:[^()]+\)$"
)


def script_gate_ids():
    """The repo-local gate list the script falls back to (read, not guessed)."""
    text = SCRIPT.read_text(encoding="utf-8")
    block = re.search(r"^DEFAULT_GATES=\((.*?)\)\s*$", text, re.S | re.M)
    assert block, "run-aiggp-gates.sh no longer declares DEFAULT_GATES"
    return block.group(1).split()


def expected_gate_ids():
    """Every gate the absent-framework run must name: the declared suite (when
    the overlay is present) plus the repo-local `rust-warnings` gate."""
    ids = None
    if SUITE.is_file():
        ids = [g["id"] for g in json.loads(SUITE.read_text(encoding="utf-8"))["gates"]]
        if set(ids) != set(script_gate_ids()):
            raise AssertionError("the suite and the script's DEFAULT_GATES disagree")
    else:
        ids = script_gate_ids()
    return set(ids) | {"rust-warnings"}


class GateWiring(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with tempfile.TemporaryDirectory() as tmp:
            empty = Path(tmp)
            env = {k: v for k, v in os.environ.items()
                   if k not in ("DEVGATE_ROOT", "AIGGP_REPO")}
            env["DEVGATE_ROOT"] = str(empty)
            run = subprocess.run(
                ["bash", str(SCRIPT)], capture_output=True, text=True, env=env,
                cwd=str(ROOT), timeout=120,
            )
        cls.result = run
        cls.lines = [l for l in run.stdout.splitlines() if l.startswith("gate-report: ")]

    def reports(self):
        parsed = {}
        for line in self.lines:
            m = REPORT.match(line)
            self.assertIsNotNone(m, f"non-conforming gate-report line: {line!r}")
            name, result, checked, rest = m.groups()
            self.assertNotIn(name, parsed, f"duplicate gate-report for {name}")
            parsed[name] = (result, int(checked), rest)
        return parsed

    # spec: gate-wire-03
    def test_absent_framework_reports_every_gate_with_a_named_reason(self):
        expected = expected_gate_ids()
        self.assertEqual(self.result.returncode, 2, self.result.stderr)
        reports = self.reports()

        missing = expected - set(reports)
        self.assertEqual(missing, set(), f"gates dropped silently: {sorted(missing)}")
        self.assertEqual(set(reports) - expected, set(),
                         "the run invented a gate the declaration does not carry")

        for name, (result, checked, rest) in reports.items():
            with self.subTest(gate=name):
                self.assertEqual(result, "NOT_RUN",
                                 "an absent framework can never be green")
                self.assertEqual(checked, 0)
                surfaces = REASON.match(rest)
                self.assertIsNotNone(surfaces, f"no subject/standard binding: {rest!r}")
                reason = surfaces.group("surfaces")
                self.assertTrue(reason.strip(), "an anonymous skip is not accepted")
                self.assertNotIn(reason.strip(), {"-", "skip", "unknown"},
                                 "a placeholder is not a named reason")
                # The absent item itself is named, not just "could not run".
                self.assertIn("DEVGATE_ROOT", reason,
                              f"the reason does not name the absent input: {reason!r}")

    # spec: gate-wire-02
    def test_every_gate_report_matches_the_uniform_contract(self):
        self.assertEqual(self.result.returncode, 2, self.result.stderr)
        self.assertEqual(len(self.lines), len(expected_gate_ids()),
                         "one gate-report line per gate is the contract")
        reports = self.reports()
        for name, (result, checked, rest) in reports.items():
            with self.subTest(gate=name):
                self.assertIn(result, {"OK", "FAIL", "NOT_RUN"})
                # Zero evaluated inputs are NOT_RUN, never green.
                if checked == 0:
                    self.assertEqual(result, "NOT_RUN",
                                     "zero checked inputs must not report OK")
                self.assertRegex(rest, r" \(subject sha256:.+, standard sha256:.+\)$")

    # spec: gate-wire-01
    def test_ci_workflow_wires_the_suite_checks(self):
        """The CI half: history, floors, ledger, the suite root and the
        deny-list handoff. The live run on the enrolled runner is CI-run
        evidence, not something this file can prove."""
        text = (ROOT / ".github" / "workflows" / "gates.yml").read_text(
            encoding="utf-8"
        )
        # Full history for the slice ledger and the range/tree scanners.
        self.assertRegex(text, r"fetch-depth:\s*0")
        # The Python floor runner and the slice-ledger check run in CI.
        self.assertIn("tests/gen_floors.py", text)
        self.assertIn("scripts/slice_ledger.py check", text)
        # The suite is rooted at the checked-out framework overlay.
        self.assertRegex(text, r"DEVGATE_ROOT:\s*\.devgate")
        self.assertIn("bash scripts/run-aiggp-gates.sh", text)
        # The topology deny-list arrives as a secret, is written to a temp
        # file for the suite step only, and is never committed or echoed.
        self.assertIn("secrets.TOPOLOGY_DENYLIST", text)
        self.assertRegex(text, r'export TOPOLOGY_DENYLIST="\$\(mktemp\)"')
        self.assertRegex(
            text,
            r"printf '%s' \"\$TOPOLOGY_DENYLIST_JSON\" > \"\$TOPOLOGY_DENYLIST\"",
        )
        for line in text.splitlines():
            if "TOPOLOGY_DENYLIST_JSON" in line and "secrets." not in line:
                self.assertNotRegex(
                    line, r"\becho\b", "the deny-list value must never be echoed"
                )

    # spec: gate-wire-01
    def test_local_check_runs_the_same_suite_checks(self):
        """The local half: the same floor, ledger and suite invocations."""
        text = (ROOT / "scripts" / "check-local.sh").read_text(encoding="utf-8")
        self.assertIn("tests/gen_floors.py", text)
        self.assertIn("scripts/slice_ledger.py check", text)
        self.assertIn("scripts/run-aiggp-gates.sh", text)
        self.assertRegex(
            text, r"DEVGATE_ROOT=\.devgate\s+bash\s+scripts/run-aiggp-gates\.sh"
        )
        # The Rust gates the CI job runs are the ones check-local already runs.
        for command in (
            "cargo fmt --all -- --check",
            "cargo test --locked",
            "cargo test --locked --all-features",
            "cargo clippy --locked --all-targets --all-features -- -D warnings",
            "cargo build --locked --release --all-features",
        ):
            self.assertIn(command, text)

    def test_ci_workflow_invokes_the_suite(self):
        gates = (ROOT / ".github" / "workflows" / "gates.yml").read_text(encoding="utf-8")
        # The CI job must set the framework root and call this exact script.
        self.assertRegex(gates, re.compile(r"DEVGATE_ROOT:\s*\.devgate"))
        self.assertRegex(gates, re.compile(r"bash scripts/run-aiggp-gates\.sh"))


if __name__ == "__main__":
    unittest.main()
