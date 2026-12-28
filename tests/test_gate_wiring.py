# spec: gate-wire-01, gate-wire-02, gate-wire-03
"""The AIGGP gate suite's wiring and its uniform report contract, run as a
real process (gate-wire-02, gate-wire-03), plus the CI/local wiring half
(gate-wire-01).

The run below has no framework checkout, so every gate must terminate
`NOT_RUN` with the absent item named -- never a silent drop, never green.
Placeholder paths only; nothing here needs cargo or a GPU.
"""
import hashlib
import json
import os
import re
import shutil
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
        # Every CI job owns a fresh source clone; no shared or private path is
        # hardcoded, and the wrapper receives it explicitly.
        self.assertIn('source="$RUNNER_TEMP/upstream-source"', text)
        self.assertIn('git clone --quiet "${{ vars.RUSTILIO_UPSTREAM_URL }}" "$source"', text)
        self.assertIn('--source "$RUSTILIO_SOURCE" -- bash -e -c', text)
        self.assertNotIn('source="$RUNNER_TEMP/nvdriver', text)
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
        self.assertIn("python3 -B scripts/rebuild.py -- bash -e -c '", text)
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


NVD_SCRIPTS = (
    ROOT / "scripts" / "nvdriver" / "sprint02-baseline.sh",
    ROOT / "scripts" / "nvdriver" / "sprint03-evidence.sh",
)

LIB = ROOT / "scripts" / "nvdriver" / "evidence-lib.sh"

# Option/value pairs that historically swallowed --run as a value (the old
# `${2:?...}` check only rejected empty values).
SWALLOW_ARGS = (
    ("--out", "--run"),
    ("--expect-host", "--run"),
    ("--host-class", "--run"),
)

SWALLOW_ARGS_SPRINT03 = SWALLOW_ARGS + (("--firmware-sha256", "--run"),)


class NvdriverHarnessFailClosed(unittest.TestCase):
    """The sprint harnesses are real code again (no-stub rule). These tests
    pin their fail-closed contract in place of the old tests that pinned an
    inert notice:

    1. --run refuses without explicit approval and writes no bundle;
    2. a deny-file match refuses even with approval;
    3. option values can never swallow --run (need_value rejects any
       option-like value with a usage error);
    4. sourcing the library has no side effects;
    5. the identity scrub redacts hostname, serial and UUID from captures;
    6. dry-run writes only NOT_RUN placeholders and executes no capture."""

    @classmethod
    def setUpClass(cls):
        cls.bash = shutil.which("bash")
        assert cls.bash, "bash is required for the nvdriver regression"

    def run_script(self, path, args, env_extra=None, files=None):
        with tempfile.TemporaryDirectory() as tmp:
            env = {"PATH": os.environ.get("PATH", ""), "HOME": tmp}
            env.update(env_extra or {})
            for name, content in (files or {}).items():
                (Path(tmp) / name).write_text(content, encoding="utf-8")
            run = subprocess.run(
                [self.bash, str(path), *args], capture_output=True, text=True,
                env=env, cwd=tmp, timeout=60,
            )
            leftovers = sorted(p.name for p in Path(tmp).iterdir())
            texts = {str(p.relative_to(tmp)): p.read_text(encoding="utf-8", errors="replace")
                     for p in Path(tmp).rglob("*") if p.is_file()}
        return run, leftovers, texts

    def test_run_refuses_without_approval_and_writes_nothing(self):
        for path in NVD_SCRIPTS:
            with self.subTest(script=path.name):
                run, leftovers, _ = self.run_script(path, ("--run",))
                self.assertEqual(run.returncode, 3, run.stderr)
                self.assertIn("REFUSED (--run)", run.stderr)
                self.assertEqual(leftovers, [], "refusal must write no bundle")

    def test_deny_file_refuses_even_with_approval(self):
        host = subprocess.run(["hostname"], capture_output=True,
                              text=True, check=True).stdout.strip()
        deny = "sha256:" + hashlib.sha256(host.encode("utf-8")).hexdigest() + "\n"
        for path in NVD_SCRIPTS:
            with self.subTest(script=path.name):
                run, leftovers, _ = self.run_script(
                    path, ("--run", "--expect-host", host),
                    env_extra={"RUSTILIO_ALLOW_GPU": "1",
                               "RUSTILIO_GPU_HOST_DENYLIST": "deny.txt"},
                    files={"deny.txt": deny})
                self.assertEqual(run.returncode, 3, run.stderr)
                self.assertIn("denylist", run.stderr)
                self.assertEqual(leftovers, ["deny.txt"],
                                 "refusal must write no bundle")

    def test_option_values_cannot_swallow_run(self):
        cases = {NVD_SCRIPTS[0]: SWALLOW_ARGS, NVD_SCRIPTS[1]: SWALLOW_ARGS_SPRINT03}
        for path in NVD_SCRIPTS:
            for args in cases[path]:
                with self.subTest(script=path.name, args=args):
                    run, leftovers, _ = self.run_script(path, args)
                    self.assertEqual(run.returncode, 2, run.stderr)
                    self.assertIn("usage error", run.stderr)
                    self.assertEqual(leftovers, [])

    def test_library_sources_without_side_effects(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = subprocess.run(
                [self.bash, "-c", '. "$1"; echo SOURCED_OK', "old-caller", str(LIB)],
                capture_output=True, text=True,
                env={"PATH": os.environ.get("PATH", "")}, cwd=tmp, timeout=60,
            )
            leftovers = sorted(p.name for p in Path(tmp).iterdir())
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("SOURCED_OK", run.stdout)
        self.assertEqual(leftovers, [], "sourcing must write nothing")

    def test_identity_scrub_redacts_hostname_serial_uuid(self):
        fixture = ("<serial_number>SN-SYNTHETIC-0001</serial_number>\n"
                   "echo from synthetic-host\n"
                   "UUID: GPU-00000000-0000-0000-0000-000000000001\n")
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp) / "capture.txt"
            f.write_text(fixture, encoding="utf-8")
            run = subprocess.run(
                [self.bash, "-c",
                 'HOST_NOW=synthetic-host; . "$1"; scrub_file "$2" synthetic-host; cat "$2"',
                 "t", str(LIB), str(f)],
                capture_output=True, text=True,
                env={"PATH": os.environ.get("PATH", "")}, cwd=tmp, timeout=60,
            )
            out = run.stdout
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertNotIn("SN-SYNTHETIC-0001", out)
        self.assertNotIn("synthetic-host", out)
        self.assertNotIn("GPU-00000000-0000-0000-0000-000000000001", out)
        self.assertGreaterEqual(out.count("sha256:"), 3)

    def test_dry_run_writes_placeholders_and_probes_nothing(self):
        for path in NVD_SCRIPTS:
            with self.subTest(script=path.name):
                run, leftovers, texts = self.run_script(
                    path, ("--out", "bundle", "--dry-run"))
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertIn("DRY-RUN complete", run.stdout)
                self.assertTrue(leftovers, "dry-run records the bundle shape")
                bundle = texts.get("bundle/meta.json", "")
                self.assertIn("NOT_RUN", bundle)
                for name in ("bundle/check-cuda.log", "bundle/negative.log"):
                    self.assertIn("dry-run", texts.get(name, ""),
                                  f"{name}: dry-run must be a placeholder")


if __name__ == "__main__":
    unittest.main()
