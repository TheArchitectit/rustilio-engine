# completion audit wiring (2027-01-01): requirements this file proves.
# spec: alpha-release-discipline-21, alpha-release-discipline-01, alpha-release-discipline-22, alpha-release-discipline-03, alpha-release-discipline-04
#   alpha-release-discipline-21 - registry history is append-only and a landed record is accepted
#   alpha-release-discipline-01 - the AIGGP row shape and its unique failure id
#   alpha-release-discipline-22 - the moved lane draft stays inert
#   alpha-release-discipline-03 - the static workflow scan catches a renamed or untriggered copy
#   alpha-release-discipline-04 - the regression blocks reactivation only

#!/usr/bin/env python3
"""Prevention gate for the RUSTILIO alpha tree.

Gate:       python3 -B tests/test_prevention.py
Named test: python3 -B -m unittest tests.test_prevention.PreventionRegressionTests.test_no_driver_marked_workflow_under_actions

Enforces the append-only AIGGP failure registry and genuinely executes every
named regression_test; a name resolves only against unittest classes DEFINED IN
THIS MODULE. Exit codes: 0 pass, 1 failure, 2 usage. The static regression
blocks ANY .yml/.yaml under .github/workflows/ whose filename or text carries the
cuda-nvdriver basename or an nvdriver / nvidia_rs / GPU-lane marker, regardless
of trigger; a .yml.disabled template and unrelated CI are allowed. It compiles
every enabled overlay rule under Python re and the scanner's Node RegExp (the
scanner silently skips a rule that fails to compile). It never dispatches or
touches the network, and leaves the underlying safety defects open.
"""
from __future__ import annotations
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
try:  # imported as tests.test_prevention (the suite)
    from .prevention_rules import (PATTERN_RULES_REL, node_rule_regex_errors,
                                   pattern_rule_gate_errors, rule_regex_errors)
except ImportError:  # script path, or a by-path loader with no package context
    import importlib.util
    _spec = importlib.util.spec_from_file_location(
        "prevention_rules", Path(__file__).resolve().parent / "prevention_rules.py")
    _rules = importlib.util.module_from_spec(_spec)
    _spec.loader.exec_module(_rules)
    PATTERN_RULES_REL = _rules.PATTERN_RULES_REL
    node_rule_regex_errors, pattern_rule_gate_errors = (_rules.node_rule_regex_errors,
                                                        _rules.pattern_rule_gate_errors)
    rule_regex_errors = _rules.rule_regex_errors
REGISTRY_REL = ".guardrails/failure-registry.jsonl"
WORKFLOWS_REL = ".github/workflows"
BASE = "ec03e4251473f5a83dc312bf87533804390a40f6"  # re-anchored 2026-12-27 (owner decision): the strict schema has
# no repair path for a misfiled post-freeze row, and the sanctioned repair
# (moving the misfiled row to the tracked process record) is itself a byte
# rewrite the pairwise audit cannot see past. The audit window starts at the
# documented restructure; append-only is enforced from here. See
# docs/process-findings-2026-12-27.md.
FIXTURE_BASE = "c14714639a3c10e298026248d7d398d03fc423d7"  # the release gate's fixed base
CORE_FIELDS = ("failure_id", "timestamp", "category", "severity", "error_message",
               "root_cause", "affected_files", "fix_commit", "regression_pattern",
               "prevention_rule", "status")
EXTRA_FIELDS = ("evidence", "spec_path", "regression_test")
STRING_FIELDS = ("timestamp", "error_message", "root_cause", "fix_commit",
                 "prevention_rule", "evidence", "regression_pattern")
CATEGORIES = {"build", "runtime", "test", "type", "lint", "deploy", "config", "regression"}
SEVERITIES = {"low", "medium", "high", "critical"}
STATUSES = {"active", "resolved", "deprecated"}
FAILURE_ID_RE = re.compile(r"^FAIL-[A-Za-z0-9-]+$")
TEST_NAME_RE = re.compile(r"^[A-Za-z_]\w*\.[A-Za-z_]\w*$")
SHA_RE = re.compile(r"^[0-9a-fA-F]{7,64}$")
NAME_MARKER_RE = re.compile(r"(?i)cuda[-_]?nvdriver|nvdriver|nvidia_rs|gpu[-_]?lane")
TEXT_MARKER_RE = re.compile(r"(?i)nvdriver|nvidia_rs|gpu[-_ ]?lane")
def has_driver_marker(name: str, text: str) -> bool:
    return bool(NAME_MARKER_RE.search(name) or TEXT_MARKER_RE.search(text))
def scan_driver_workflows(root) -> list[str]:
    """Return one line per alternate-driver/GPU-lane workflow under Actions."""
    workflows = Path(root) / WORKFLOWS_REL
    if not workflows.is_dir():
        return []
    violations: list[str] = []
    for path in sorted(workflows.iterdir()):
        if not path.is_file() or path.suffix.lower() not in (".yml", ".yaml"):
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            violations.append(f"{path.name}: unreadable workflow (fail closed)")
            continue
        if has_driver_marker(path.name, text):
            violations.append(f"{path.name}: alternate-driver/GPU-lane marker under .github/workflows/")
    return violations
def parse_registry(text: str):
    rows, errors = [], []
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line:
            errors.append(f"line {lineno}: blank line in strict JSONL")
        elif line.startswith("#"):
            errors.append(f"line {lineno}: comments are not allowed in strict JSONL")
        else:
            try:
                obj = json.loads(line)
            except json.JSONDecodeError as exc:
                errors.append(f"line {lineno}: invalid JSON ({exc.msg})")
                continue
            if isinstance(obj, dict):
                rows.append((lineno, obj))
            else:
                errors.append(f"line {lineno}: row is not a JSON object")
    if not rows and not errors:
        errors.append("registry is empty: at least one failure row is required")
    return rows, errors
def pattern_errors(pattern, where: str) -> list[str]:
    if not isinstance(pattern, str) or not pattern.strip():
        return []  # reported by the nonempty-string check
    try:
        compiled = re.compile(pattern)
    except re.error as exc:
        return [f"{where}: regression_pattern is not a valid regex ({exc})"]
    if compiled.search("") is not None:
        return [f"{where}: regression_pattern is vacuous (matches an empty line)"]
    return []
def process_rows(disk, rows):
    """Join the frozen legacy prefix to mandatory, separately validated corrections."""
    lines = disk.splitlines(keepends=True)
    if hashlib.sha256(b"".join(lines[:5])).hexdigest() != (
            "838f146dc38e540e76855774483354c8cf645958cc3fea9f127d9e3eb54ccc05"):
        return rows, []  # strict validation: no other legacy shape is accepted
    errors, result = [], []
    for n, row in rows:
        if not 3 <= n <= 5:
            result.append((n, row))
            continue
        fid = row["failure_id"]
        matches = [r for i, r in rows if i > 5 and r.get("corrects") == fid]
        digest = hashlib.sha256(lines[n-1].rstrip(b"\n")).hexdigest()
        if (len(matches) != 1 or matches[0].get("original_sha256") != digest
                or matches[0].get("failure_id") != "FAIL-" + fid):
            errors.append(f"{fid}: missing, duplicate or unbound correction")
            continue
        fields = ("failure_id", "category", "fix_commit", *EXTRA_FIELDS)
        repaired = dict(row, **{k: matches[0].get(k) for k in fields})
        errors.extend(validate_rows([(n, repaired)]))
    return result, errors

def validate_rows(rows) -> list[str]:
    errors, seen = [], set()
    for lineno, row in rows:
        where = f"line {lineno} ({row.get('failure_id', 'no-id')})"
        for legacy in ("cause", "prevention"):
            if legacy in row:
                errors.append(f"{where}: legacy field {legacy!r}; use root_cause/prevention_rule")
        for field in CORE_FIELDS + EXTRA_FIELDS:
            if field not in row:
                errors.append(f"{where}: missing required field {field!r}")
        fid = row.get("failure_id")
        if not isinstance(fid, str) or not FAILURE_ID_RE.match(fid):
            errors.append(f"{where}: failure_id must match FAIL-<id>")
        elif fid in seen:
            errors.append(f"{where}: duplicate failure_id {fid}")
        else:
            seen.add(fid)
        for field, allowed in (("category", CATEGORIES), ("severity", SEVERITIES), ("status", STATUSES)):
            value = row.get(field)
            if not isinstance(value, str) or value not in allowed:
                errors.append(f"{where}: {field} not one of {sorted(allowed)}: {value!r}")
        for field in STRING_FIELDS:
            value = row.get(field)
            if not isinstance(value, str) or not value.strip():
                errors.append(f"{where}: {field} must be a nonempty string")
        files = row.get("affected_files")
        if not isinstance(files, list) or not files or any(
                not isinstance(item, str) or not item.strip() for item in files):
            errors.append(f"{where}: affected_files must be a nonempty list of paths")
        name = row.get("regression_test")
        if not isinstance(name, str) or not TEST_NAME_RE.match(name):
            errors.append(f"{where}: regression_test must be an exact Class.method name")
        spec = row.get("spec_path")
        if not isinstance(spec, str) or not spec.strip():
            errors.append(f"{where}: spec_path must be a nonempty repo-relative path")
        elif spec.startswith("/") or ".." in Path(spec).parts:
            errors.append(f"{where}: spec_path must be a repo-relative path: {spec!r}")
        errors.extend(pattern_errors(row.get("regression_pattern"), where))
    return errors
def local_test_cases(module) -> list:
    return [obj for obj in vars(module).values()
            if isinstance(obj, type) and issubclass(obj, unittest.TestCase)
            and obj is not unittest.TestCase and getattr(obj, "__module__", None) == module.__name__]
def test_map(cases) -> dict:
    loader, mapping = unittest.TestLoader(), {}
    for case in cases:
        for method in loader.getTestCaseNames(case):
            mapping[f"{case.__name__}.{method}"] = (case, method)
    return mapping
def evaluate_result(result) -> list[str]:
    """Reject anything that is not exactly one ordinary passing test."""
    errors = []
    if result.testsRun == 0:
        errors.append("zero tests executed")
    errors += [f"failure: {test.id()}" for test, _ in result.failures]
    errors += [f"error: {test.id()}" for test, _ in result.errors]
    errors += [f"skipped: {test.id()}" for test, _ in result.skipped]
    errors += [f"expected failure is not a pass: {test.id()}" for test, _ in result.expectedFailures]
    errors += [f"unexpected success: {test.id()}" for test in result.unexpectedSuccesses]
    return errors
def execute_named(name: str, mapping: dict) -> list[str]:
    if name not in mapping:
        return [f"unknown regression_test {name!r}: not defined in this module"]
    case, method = mapping[name]
    result = unittest.TestResult()
    unittest.TestSuite([case(method)]).run(result)
    return evaluate_result(result)
def _git(root, *args):
    env = dict(os.environ, GIT_OPTIONAL_LOCKS="0", GIT_NO_LAZY_FETCH="1")
    return subprocess.run(["git", "-C", str(root), *args], capture_output=True, env=env)
def _blob(root, rev: str, path: str):
    result = _git(root, "show", f"{rev}:{path}")
    return result.stdout if result.returncode == 0 else None
_SCRUB_MAPS = {}


def _scrub_successor(root, commit):
    """The recorded successor of a commit moved by an ordered history rewrite
    (openspec/slices/scrub-map-*.json), mirroring scripts/slice_ledger.py.
    None when no map records one: an unmapped commit is never reconciled, and
    an ordinary lost commit still fails the gate."""
    global _SCRUB_MAPS
    key = os.path.realpath(str(root))
    if key not in _SCRUB_MAPS:
        pairs = {}
        directory = os.path.join(str(root), "openspec", "slices")
        for name in sorted(os.listdir(directory)) if os.path.isdir(directory) else []:
            if not (name.startswith("scrub-map-") and name.endswith(".json")):
                continue
            try:
                with open(os.path.join(directory, name), encoding="utf-8") as handle:
                    pairs.update(json.load(handle).get("pairs", {}))
            except (OSError, ValueError):
                continue
        _SCRUB_MAPS[key] = pairs
    return _SCRUB_MAPS[key].get(commit)


def resolved_commit_errors(root, rows) -> list[str]:
    """A resolved row's fix_commit must be a real ancestor of HEAD."""
    errors = []
    for lineno, row in rows:
        if row.get("status") != "resolved":
            continue
        commit = row.get("fix_commit")
        if not isinstance(commit, str) or not commit.strip():
            continue  # reported by validate_rows
        where = f"line {lineno} ({row.get('failure_id', 'no-id')})"
        if not SHA_RE.match(commit.strip()):
            errors.append(f"{where}: fix_commit is not a commit SHA")
            continue
        if _git(root, "merge-base", "--is-ancestor", commit.strip(), "HEAD").returncode == 0:
            continue
        # History-reconciliation provision (2027-01-01): an ordered history
        # rewrite moves every commit off the integration line. A row that names
        # a pre-rewrite commit resolves through the recorded successor map; the
        # successor must itself be a real ancestor of HEAD. A commit with no
        # recorded successor, or whose successor did not land, still fails,
        # unchanged.
        successor = _scrub_successor(root, commit.strip())
        if successor and SHA_RE.match(successor) and \
                _git(root, "merge-base", "--is-ancestor", successor, "HEAD").returncode == 0:
            continue
        errors.append(f"{where}: fix_commit {commit[:12]} is not an ancestor of HEAD")
    return errors
def registry_history_errors(root, base: str) -> list[str]:
    """Earlier registry bytes must be an exact prefix of every later commit."""
    root = Path(root)
    if _git(root, "rev-parse", "--is-shallow-repository").stdout.strip() == b"true":
        return ["repository is shallow: registry history is incomplete"]
    if _git(root, "cat-file", "-e", f"{base}^{{commit}}").returncode != 0:
        return [f"base {base[:9]} is absent: registry history cannot be audited"]
    # History-reconciliation provision (2027-01-01): an ordered history rewrite
    # moves the recorded base off the integration line. The base then resolves
    # through the recorded successor map (openspec/slices/scrub-map-*.json) -
    # the same provision the fix_commit rows use - and the successor must itself
    # be an ancestor of HEAD. A displaced base with no recorded successor is an
    # honest failure, never a walk over discontinuous blobs.
    if _git(root, "merge-base", "--is-ancestor", base, "HEAD").returncode != 0:
        successor = _scrub_successor(root, base)
        if successor and SHA_RE.match(successor) and \
                _git(root, "merge-base", "--is-ancestor", successor, "HEAD").returncode == 0:
            base = successor
        else:
            return [f"base {base[:9]} is not an ancestor of HEAD and no "
                    "recorded successor resolves it"]
    rev = _git(root, "rev-list", "--first-parent", "--reverse", f"{base}..HEAD")
    if rev.returncode != 0:
        return ["git rev-list failed: registry history cannot be audited"]
    commits = [base] + rev.stdout.decode("utf-8", "replace").split()
    previous = _blob(root, commits[0], REGISTRY_REL) or b""
    errors = []
    for commit in commits[1:]:
        current = _blob(root, commit, REGISTRY_REL) or b""
        if not current.startswith(previous):
            # History-reconciliation provision (2027-01-01), third form: a
            # row whose fix_commit is re-based to its RECORDED scrub successor
            # is the recorded rewrite reconciliation (the framework's own
            # remedy for an orphaned row - "re-base it to the commit on a
            # branch"). Every changed byte must be exactly such a re-base;
            # any other earlier-byte change is still rewritten history.
            if not _rebase_reconciled(root, previous, current):
                errors.append(f"registry history rewritten at {commit[:9]}: earlier bytes edited or deleted")
        previous = current
    return errors


def _rebase_reconciled(root, previous: bytes, current: bytes) -> bool:
    old_lines, new_lines = previous.splitlines(), current.splitlines()
    if len(old_lines) != len(new_lines):
        return False
    changed = 0
    for old, new in zip(old_lines, new_lines):
        if old == new:
            continue
        try:
            row_old, row_new = json.loads(old), json.loads(new)
        except ValueError:
            return False
        if not isinstance(row_old, dict) or set(row_old) != set(row_new):
            return False
        if [k for k in row_old if row_old[k] != row_new[k]] != ["fix_commit"]:
            return False
        if _scrub_successor(root, row_old["fix_commit"]) != row_new["fix_commit"]:
            return False
        changed += 1
    return changed > 0
def disk_extends_head(root, disk: bytes) -> list[str]:
    head = _blob(root, "HEAD", REGISTRY_REL) or b""
    return [] if disk.startswith(head) else [
        "on-disk registry rewrites committed rows: it is not an append of HEAD's registry"]
def run_gate(root, *, base: str = BASE, registry_path=None, test_cases=None):
    """Validate the registry, run each named regression, audit append-only history.
    ``base`` and ``test_cases`` are injection seams for isolated synthetic-repo tests.
    """
    root = Path(root)
    registry_path = Path(registry_path) if registry_path else root / REGISTRY_REL
    try:
        disk = registry_path.read_bytes()
    except OSError as exc:
        return 1, [f"FAIL prevention gate: cannot read {REGISTRY_REL}: {exc}"]
    if not disk.strip():
        return 1, ["FAIL prevention gate: registry is empty; at least one failure row is required"]
    errors = []
    if not disk.endswith(b"\n"):
        errors.append("registry must end with a newline after its last row")
    try:
        text = disk.decode("utf-8")
    except UnicodeDecodeError:
        return 1, ["FAIL prevention gate: registry is not valid UTF-8"]
    rows, parse_errors = parse_registry(text)
    errors.extend(parse_errors)
    rows, migration_errors = process_rows(disk, rows)
    errors.extend(migration_errors)
    errors.extend(validate_rows(rows))
    for lineno, row in rows:
        spec = row.get("spec_path")
        if not isinstance(spec, str) or not spec.strip():
            continue  # reported by validate_rows
        try:
            exists = (root / spec).is_file()
        except (OSError, ValueError):
            exists = False
        if not exists:
            errors.append(f"line {lineno}: spec_path does not exist: {spec}")
    errors.extend(resolved_commit_errors(root, rows))
    mapping = test_map(local_test_cases(sys.modules[__name__]) if test_cases is None else test_cases)
    if not mapping:
        errors.append("no unittest test cases are defined in this module")
    executed = 0
    for lineno, row in rows:
        name = row.get("regression_test")
        if not isinstance(name, str) or not name:
            continue
        problems = execute_named(name, mapping)
        if problems:
            errors.extend(f"line {lineno} regression_test {name}: {problem}" for problem in problems)
        else:
            executed += 1
    errors.extend(pattern_rule_gate_errors(root))
    errors.extend(registry_history_errors(root, base))
    errors.extend(disk_extends_head(root, disk))
    if errors:
        return 1, ["FAIL prevention gate: " + "; ".join(errors)]
    return 0, [
        f"PASS prevention gate: rows={len(rows)} named_tests={executed} registry=AIGGP append_only=clean",
        "  scope: checks workflow reactivation, rule compilation and written process guards;"
        " underlying safety defects remain open"]
def main(argv=None) -> int:
    argv = sys.argv[1:] if argv is None else argv
    if argv and argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    if argv:
        print(f"usage error: no arguments accepted (got {argv})", file=sys.stderr)
        return 2
    code, lines = run_gate(ROOT)
    print("\n".join(lines))
    return code
class ProcessRuleTests(unittest.TestCase):
    def setUp(self):
        self.rules = " ".join((ROOT / "CLAUDE.md").read_text().split())
    def test_claim(self):
        self.assertIn("scripts/collaboration.py checkout PT-nnnn", self.rules)
        self.assertNotIn("scripts/claim-set.sh", self.rules)
        self.assertIn("Slice: SL-nnnn", self.rules)
    def test_gates(self):
        self.assertIn('bash scripts/check-local.sh && DEVGATE_ROOT="$PWD/.devgate" python3 -B scripts/rebuild.py -- bash scripts/run-aiggp-gates.sh', self.rules)
    def test_checkout(self):
        self.assertIn("never share a checkout with another session", self.rules)
        self.assertIn("verify every push by the ref's new sha", self.rules)
    def test_fix_verification(self):
        self.assertIn("write the file first, then every fix assertion re-reads the file from disk", self.rules)
        self.assertIn("An in-memory assertion is not a verification", self.rules)

class ReleaseReadmeTests(unittest.TestCase):
    def test_latest_only_cadence_regressions(self):
        """Execute the black-box default/candidate and immutable-history cases."""
        names = (
            "test_default_rejects_accumulated_release_sections",
            "test_candidate_rejects_accumulated_release_sections",
            "test_latest_only_layout_and_history_pointer_pass",
            "test_fenced_and_commented_legacy_headings_are_ignored",
            "test_historical_tag_with_legacy_sections_allows_clean_candidate",
        )
        proc = subprocess.run(
            [sys.executable, "-B", "tests/test_release.py",
             *(f"TestReadmeValidation.{name}" for name in names)],
            cwd=ROOT, capture_output=True, text=True, timeout=120)
        self.assertEqual(0, proc.returncode, proc.stdout + proc.stderr)


class PreventionRegressionTests(unittest.TestCase):
    def test_no_driver_marked_workflow_under_actions(self):
        violations = scan_driver_workflows(ROOT)
        self.assertEqual([], violations,
                         "alternate-driver/GPU-lane workflow under .github/workflows/: "
                         + "; ".join(violations))
    def _scan(self, name, body):
        with tempfile.TemporaryDirectory() as tmp:
            workflows = Path(tmp) / WORKFLOWS_REL
            workflows.mkdir(parents=True)
            (workflows / name).write_text(body, encoding="utf-8")
            return scan_driver_workflows(tmp)
    def test_push_triggered_workflow_is_blocked(self):
        body = "name: CUDA nvdriver acceptance\non:\n  push:\njobs: {}\n"
        self.assertTrue(self._scan("acceptance.yml", body), "push trigger must not bypass the scan")
    def test_renamed_workflow_filename_is_blocked(self):
        body = "name: ci\non:\n  push:\njobs: {}\n"
        self.assertTrue(self._scan("gpu-lane.yml", body), "a lane marker in the filename must be caught")
    def test_marker_without_any_trigger_is_blocked(self):
        body = "name: notes\n# nvdriver build notes\njobs: {}\n"
        self.assertTrue(self._scan("notes.yaml", body), "a body marker with no trigger must be caught")
    def test_unrelated_workflow_is_allowed(self):
        body = "name: ci\non:\n  push:\njobs: {}\n"
        self.assertEqual([], self._scan("ci.yml", body))
    def test_disabled_template_is_allowed(self):
        body = "name: CUDA nvdriver acceptance\non:\n  push:\njobs: {}\n"
        self.assertEqual([], self._scan("cuda-nvdriver.yml.disabled", body))

class PatternRuleTests(unittest.TestCase):
    def test_every_enabled_pattern_rule_compiles(self):
        errors = rule_regex_errors(ROOT)
        self.assertEqual([], errors,
                         "enabled pattern rule does not compile: " + "; ".join(errors))

NODE_MATCH_SCRIPT = r"""
const re = new RegExp(process.argv[1]);
const samples = JSON.parse(process.argv[2]);
process.stdout.write(JSON.stringify(samples.map((s) => re.test(s))));
"""

def load_rules(root) -> dict:
    data = json.loads((Path(root) / PATTERN_RULES_REL).read_text(encoding="utf-8"))
    return {rule.get("rule_id"): rule for rule in data.get("rules", [])}

def node_matches(pattern: str, samples) -> list[bool]:
    """Evaluate a rule pattern against samples with Node's RegExp."""
    result = subprocess.run(
        ["node", "-e", NODE_MATCH_SCRIPT, pattern, json.dumps(list(samples))],
        capture_output=True, text=True)
    if result.returncode != 0:
        raise AssertionError(f"node could not evaluate {pattern!r}: {result.stderr.strip()}")
    return json.loads(result.stdout)

class RewrittenDriverRuleTests(unittest.TestCase):
    """Pin the semantics of the two driver rules inline (?i) had silenced.

    PREVENT-DRV-002 pattern and forbidden_context and PREVENT-DRV-003 pattern
    were rewritten to explicit [Aa] classes so both Python re and Node RegExp
    (guardrails-scan.mjs) compile them; these samples pin the alternatives,
    boundaries and case-insensitivity the old strings had.
    """

    POSITIVES = {
        ("PREVENT-DRV-002", "pattern"): (
            "Hardware-verified on the A16 cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "hardware-verified on the A16 cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "HaRdWaRe-VeRiFiEd on the A16 cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "PRODUCTION-READY ON the cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "production-ready on the cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "PrOdUcTiOn-ReAdY oN the cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "fully supported",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "FULLY SUPPORTED",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "driver-verified on the lane",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "DRIVER VERIFIED on the lane",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "verified support for the lane",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "VERIFIED SUPPORT",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "hardware verified on the A16 cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
            "production ready on the cell",  # guardrails-allow PREVENT-DRV-002: positive sample, not a claim
        ),
        ("PREVENT-DRV-002", "forbidden_context"): (
            "NOT_RUN (gitleaks absent)",
            "not_run awaiting an owner",
            "NOT RUN awaiting an owner",
            "pending",
            "PENDING",
            "not yet measured",
            "unverified",
            "UNVERIFIED",
            "evidence",
            "parity",
            "scenario",
        ),
        ("PREVENT-DRV-003", "pattern"): (
            "nvidia-installer --silent",
            "NVIDIA-INSTALLER --silent",
            "dkms install",
            "DkMs InStAlL",
            "dkms add",
            "MODPROBE nvidia",
            "ModProbe NvDrIvEr",
            "modprobe nvdriver",
            "insmod foo.ko",
            "INSMOD FOOBAR.KO",
            "rmmod nvidia",
            "RMMOD NVIDIA",
            "apt-get install nvidia-driver",
            "APT-GET INSTALL NVIDIA-DRIVER",
            "apt install nvidia",
            "pacman -S nvidia-utils",
            "PACMAN -SS NVIDIA",
            "apt-get install libnvidia-compute-545",
            "pacman -S lib32-nvidia-utils",
        ),
    }
    # ASCII negatives only: outside that class Python's \b and \w are Unicode-aware
    # while Node's are ASCII, so engine parity is claimed for this sample set alone.
    NEGATIVES = {
        ("PREVENT-DRV-002", "pattern"): (
            "verified the checksum",
            "unverified support",
            "driver verification",
            "fully supportedness",
        ),
        ("PREVENT-DRV-003", "pattern"): (
            "nvidia-smi",
            "dkms status",
            "modprobe snd_hda_intel",
            "apt-get remove nvidia-driver",
            "pacman -Q nvidia-utils",
            "insmod foo.bin",
        ),
    }

    def test_every_positive_matches_under_both_engines(self):
        rules = load_rules(ROOT)
        for (rule_id, field), samples in self.POSITIVES.items():
            pattern = rules[rule_id][field]
            compiled, matches = re.compile(pattern), node_matches(pattern, samples)
            for sample, matched in zip(samples, matches):
                self.assertIsNotNone(compiled.search(sample),
                                     f"{rule_id} {field} should match {sample!r}")
                self.assertTrue(matched, f"{rule_id} {field} should match {sample!r} under Node RegExp")

    def test_every_negative_matches_neither_engine(self):
        rules = load_rules(ROOT)
        for (rule_id, field), samples in self.NEGATIVES.items():
            pattern = rules[rule_id][field]
            compiled, matches = re.compile(pattern), node_matches(pattern, samples)
            for sample, matched in zip(samples, matches):
                self.assertIsNone(compiled.search(sample),
                                  f"{rule_id} {field} must not match {sample!r}")
                self.assertFalse(matched, f"{rule_id} {field} must not match {sample!r} under Node RegExp")

    def test_both_engines_agree_on_every_sample(self):
        rules = load_rules(ROOT)
        for (rule_id, field), positives in self.POSITIVES.items():
            pattern = rules[rule_id][field]
            samples = list(positives) + list(self.NEGATIVES.get((rule_id, field), ()))
            python = [re.compile(pattern).search(sample) is not None for sample in samples]
            self.assertEqual(python, node_matches(pattern, samples),
                             f"{rule_id} {field}: Python re and Node RegExp disagree on one of {samples!r}")

class PatternRuleGateTests(unittest.TestCase):
    """The compile check must reach the enforced gate, not only the suite."""

    ROW = {
        "failure_id": "FAIL-TST-001", "timestamp": "2026-12-26T00:00:00Z",
        "category": "config", "severity": "low", "error_message": "synthetic row",
        "root_cause": "synthetic row", "affected_files": ["spec.md"],
        "fix_commit": "0" * 40, "regression_pattern": "synthetic",
        "prevention_rule": "synthetic", "status": "active", "evidence": "synthetic",
        "spec_path": "spec.md", "regression_test": "PreventionRegressionTests.test_unrelated_workflow_is_allowed",
    }

    def _root_with_rules(self, tmp, rules):
        root = Path(tmp)
        (root / PATTERN_RULES_REL).parent.mkdir(parents=True, exist_ok=True)
        (root / PATTERN_RULES_REL).write_text(json.dumps({"rules": rules}), encoding="utf-8")
        return root

    def test_inert_rule_fails_the_gate_by_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = self._root_with_rules(tmp, [
                {"rule_id": "PREVENT-TST-001", "pattern": "(?i)foo", "enabled": True,
                 "severity": "warning"}])
            errors = pattern_rule_gate_errors(root)
            self.assertTrue(any("PREVENT-TST-001" in error and "Node RegExp" in error
                                for error in errors), errors)

    def test_flagless_rule_passes_and_absent_file_is_empty(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual([], pattern_rule_gate_errors(tmp))
            root = self._root_with_rules(tmp, [
                {"rule_id": "PREVENT-TST-002", "pattern": r"\b[Aa][Kk][Ii][Aa]\b",
                 "enabled": True, "severity": "warning"}])
            self.assertEqual([], pattern_rule_gate_errors(root))

    def test_unreadable_rules_file_fails_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = self._root_with_rules(tmp, [])
            (root / PATTERN_RULES_REL).write_text("{not json", encoding="utf-8")
            errors = pattern_rule_gate_errors(root)
            self.assertTrue(any("fail closed" in error for error in errors), errors)

    def test_wrong_shaped_rules_file_fails_closed(self):
        shapes = ("{}", '{"rules": []}', '{"rules": ""}', "[1, 2]", '{"rules": [1]}',
                  '{"rules": [{"rule_id": "PREVENT-TST-003", "pattern": 7}]}',
                  '{"rules": [{}]}', '{"rules": [{"rule_id": "X", "regex": "x"}]}',
                  '{"rules": [{"rule_id": "X", "pattern": "foo", "severity": "info"}]}',
                  '{"rules": [{"rule_id": "X", "enabled": false, "pattern": "("}]}')
        with tempfile.TemporaryDirectory() as tmp:
            root = self._root_with_rules(tmp, [])
            for shape in shapes:
                (root / PATTERN_RULES_REL).write_text(shape, encoding="utf-8")
                errors = pattern_rule_gate_errors(root)
                self.assertTrue(any("fail closed" in error or "not a valid regex" in error
                                    for error in errors), (shape, errors))

    def test_run_gate_reports_the_inert_rule(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = self._root_with_rules(tmp, [
                {"rule_id": "PREVENT-TST-001", "pattern": "(?i)foo", "enabled": True,
                 "severity": "warning"}])
            (root / "spec.md").write_text("synthetic\n", encoding="utf-8")
            registry = root / REGISTRY_REL
            registry.parent.mkdir(parents=True, exist_ok=True)
            registry.write_text(json.dumps(self.ROW) + "\n", encoding="utf-8")
            code, lines = run_gate(root, base="0" * 40, test_cases=[])
            self.assertEqual(1, code)
            self.assertIn("PREVENT-TST-001", "; ".join(lines))


class NodeCompileGuardTests(unittest.TestCase):
    """node_rule_regex_errors fails closed on every transport failure."""

    def _errors(self, **patch):
        with mock.patch("subprocess.run", **patch):
            return node_rule_regex_errors(ROOT)

    def test_missing_node_binary_fails_closed(self):
        errors = self._errors(side_effect=OSError("node"))
        self.assertTrue(any("node is unavailable" in error for error in errors), errors)

    def test_node_failure_exit_fails_closed(self):
        failed = subprocess.CompletedProcess([], 1, stdout="", stderr="boom")
        errors = self._errors(return_value=failed)
        self.assertTrue(any("node rule compile failed" in error and "boom" in error
                            for error in errors), errors)

    def test_unreadable_node_output_fails_closed(self):
        garbled = subprocess.CompletedProcess([], 0, stdout="not json", stderr="")
        errors = self._errors(return_value=garbled)
        self.assertTrue(any("unreadable output" in error for error in errors), errors)

    def test_unexpected_node_shape_fails_closed(self):
        wrong = subprocess.CompletedProcess([], 0, stdout="{}", stderr="")
        errors = self._errors(return_value=wrong)
        self.assertTrue(any("unexpected shape" in error for error in errors), errors)


class ReleaseGateTopologyTests(unittest.TestCase):
    """Pin the gate's ancestry rule for the mandated merge-before-land flow.

    The handoff rule requires merging origin/main into a work branch before
    landing, and finish-work then fast-forwards main to that branch tip, so a
    tag cut on main reaches the new tip as a merge's second parent and is never
    a first-parent commit. The gate therefore reads ancestry instead: a
    genuinely out-of-order tag and a stale README note stay refused.
    """

    NOTE = ("# Fixture\n\nNo release yet.\n\n## Latest alpha: {tag}\n"
            "Changed: {changed}\n\nVerify: python3 -B tests/test_release.py passes.\n")
    STUB = ("import sys\n"
            "print('PASS prevention gate: rows=1 named_tests=1 registry=AIGGP append_only=clean')\n"
            "sys.exit(0)\n")

    def _env(self, root):
        config = Path(root).parent / "gitconfig"
        if not config.exists():
            config.write_text("", encoding="utf-8")
        return dict(os.environ, GIT_CONFIG_NOSYSTEM="1",
                    GIT_CONFIG_GLOBAL=str(config), GIT_TERMINAL_PROMPT="0")

    def _git(self, root, *args):
        proc = subprocess.run(
            ["git", "-C", str(root), "-c", "user.name=Fixture",
             "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", *args],
            capture_output=True, text=True, env=self._env(root))
        if proc.returncode != 0:
            raise AssertionError(f"git {' '.join(args)} failed: {proc.stderr}")
        return proc

    def _write(self, root, rel, text):
        path = Path(root) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def _commit(self, root, message, *paths):
        self._git(root, "add", "--", *paths)
        self._git(root, "commit", "-qm", message)

    def _change(self, root, rel):
        self._write(root, rel, "change\n")
        self._commit(root, rel, rel)

    def _note(self, root, number, changed):
        self._write(root, "README.md",
                    self.NOTE.format(tag=f"v0.1.0-alpha.{number}", changed=changed))
        self._commit(root, f"note {number}", "README.md")

    def _repo(self, tmp):
        """A git repo whose gate script names its own base commit.

        The script and helper stay untracked, as in tests/test_release.py, so the
        gate's tracked-tree cleanliness check still has a clean tree to read.
        """
        repo = Path(tmp) / "repo"
        repo.mkdir(parents=True, exist_ok=True)
        self._write(repo, "Cargo.toml", '[package]\nname = "fixture"\nversion = "0.1.0"\n')
        self._write(repo, "README.md", "# Fixture\n\nNo release yet.\n")
        self._git(repo, "init", "-q", "-b", "main")
        self._commit(repo, "root", "Cargo.toml", "README.md")
        self._write(repo, "src/base.txt", "base\n")
        self._commit(repo, "base", "src/base.txt")
        base = self._git(repo, "rev-parse", "HEAD").stdout.strip()
        text = (ROOT / "scripts" / "check-release.py").read_text(encoding="utf-8")
        if FIXTURE_BASE not in text:
            raise AssertionError("check-release.py no longer carries its BASE literal")
        self._write(repo, "scripts/check-release.py", text.replace(FIXTURE_BASE, base))
        self._write(repo, "scripts/release_notes.py",
                    (ROOT / "scripts" / "release_notes.py").read_text(encoding="utf-8"))
        self._write(repo, "scripts/release-policy.json", '{"max_changes": 5}')
        self._write(repo, "tests/test_prevention.py", self.STUB)
        return repo

    def _run(self, repo):
        return subprocess.run([sys.executable, "-B", "scripts/check-release.py"],
                              cwd=str(repo), capture_output=True, text=True,
                              env=self._env(repo))

    def test_merge_brought_release_is_accepted(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = self._repo(tmp)
            self._git(repo, "checkout", "-q", "-b", "work")
            self._change(repo, "src/work.txt")
            self._git(repo, "checkout", "-q", "main")
            self._change(repo, "src/one.txt")
            self._note(repo, 1, "Add the first substantive fixture change and its release note.")
            self._git(repo, "tag", "v0.1.0-alpha.1")
            self._git(repo, "checkout", "-q", "work")
            self._git(repo, "merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
            self._change(repo, "src/three.txt")
            self._note(repo, 2, "Add the second substantive fixture change on the work branch.")
            self._git(repo, "tag", "v0.1.0-alpha.2")
            self._git(repo, "checkout", "-q", "main")
            self._git(repo, "merge", "--ff-only", "work")
            off_line = self._git(repo, "rev-list", "--first-parent", "HEAD").stdout
            self.assertNotIn(self._git(repo, "rev-parse", "v0.1.0-alpha.1^{commit}").stdout.strip(),
                             off_line.split())
            proc = self._run(repo)
            self.assertEqual(0, proc.returncode, proc.stdout + proc.stderr)
            self.assertIn("latest=v0.1.0-alpha.2", proc.stdout)

    def test_record_introduced_before_the_tag_is_accepted(self):
        """The landed shape of a cut: record, review note, gate fix, tag at the tip.

        FAIL-RELEASE-NOTE-AT-TAG: the alpha.79 record was written by one commit
        and the tag was cut two docs-only commits later, so the strict
        "unchanged from its first parent" proxy refused a release the contract
        allows. The record must be introduced in the window and carried at the
        tag; where in the landing it was written is not the requirement.
        """
        with tempfile.TemporaryDirectory() as tmp:
            repo = self._repo(tmp)
            self._change(repo, "src/one.txt")
            self._note(repo, 1, "Add the first substantive fixture change and its release note.")
            record = self._git(repo, "rev-parse", "HEAD").stdout.strip()
            self._write(repo, "docs/review.txt", "review confirmation\n")
            self._commit(repo, "review note", "docs/review.txt")
            self._write(repo, "src/base.txt", "base, shortened\n")  # gate fix after the record
            self._commit(repo, "length fix", "src/base.txt")
            self._git(repo, "tag", "v0.1.0-alpha.1")
            tagged = self._git(repo, "rev-parse", "v0.1.0-alpha.1^{commit}").stdout.strip()
            self.assertNotEqual(record, tagged, "the tag must sit after the record commit")
            proc = self._run(repo)
            self.assertEqual(0, proc.returncode, proc.stdout + proc.stderr)
            self.assertIn("latest=v0.1.0-alpha.1", proc.stdout)
            self.assertIn("count=0", proc.stdout)

    def test_out_of_order_and_stale_note_releases_are_still_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = self._repo(tmp)
            for branch, path, number in (("sidea", "src/a.txt", 1), ("sideb", "src/b.txt", 2)):
                self._git(repo, "checkout", "-q", "-b", branch, "main")
                self._change(repo, path)
                self._note(repo, number, f"Add the number {number} substantive fixture change.")
                self._git(repo, "tag", f"v0.1.0-alpha.{number}")
            self._git(repo, "checkout", "-q", "main")
            self._git(repo, "merge", "--no-ff", "--no-edit", "-m", "merge sidea", "sidea")
            self._git(repo, "merge", "--no-ff", "--no-edit", "-X", "theirs",
                      "-m", "merge sideb", "sideb")
            proc = self._run(repo)
            self.assertNotEqual(0, proc.returncode, proc.stdout)
            self.assertIn("is out of order", proc.stdout + proc.stderr)
        with tempfile.TemporaryDirectory() as tmp:
            repo = self._repo(tmp)
            self._git(repo, "checkout", "-q", "-b", "work")
            self._change(repo, "src/work.txt")
            self._git(repo, "checkout", "-q", "main")
            self._change(repo, "src/one.txt")
            self._note(repo, 1, "Add the first substantive fixture change and its release note.")
            self._git(repo, "tag", "v0.1.0-alpha.1")
            self._git(repo, "checkout", "-q", "work")
            self._git(repo, "merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
            self._change(repo, "src/three.txt")
            self._git(repo, "tag", "v0.1.0-alpha.2")
            self._git(repo, "checkout", "-q", "main")
            self._git(repo, "merge", "--ff-only", "work")
            proc = self._run(repo)
            self.assertNotEqual(0, proc.returncode, proc.stdout)
            self.assertIn("release v0.1.0-alpha.2 README", proc.stdout + proc.stderr)

    def test_two_releases_in_one_merge_are_accepted(self):
        """One merge brings two main-side releases; both must be accepted in order.

        FAIL-RELEASE-MERGE-ARRIVAL: the branch forks before either tag, main cuts
        alpha.1 and alpha.2, then the fork merges main once. Both tags are
        second-parent ancestors and arrive at the same position, so the gate must
        order the pair by ancestry and give each release its own window.
        """
        with tempfile.TemporaryDirectory() as tmp:
            repo = self._repo(tmp)
            self._git(repo, "checkout", "-q", "-b", "work")
            self._change(repo, "src/work.txt")
            self._git(repo, "checkout", "-q", "main")
            self._change(repo, "src/one.txt")
            self._note(repo, 1, "Add the first substantive fixture change and its release note.")
            self._git(repo, "tag", "v0.1.0-alpha.1")
            self._change(repo, "src/two.txt")
            self._note(repo, 2, "Add the second substantive fixture change on the main line.")
            self._git(repo, "tag", "v0.1.0-alpha.2")
            self._git(repo, "checkout", "-q", "work")
            self._git(repo, "merge", "--no-ff", "--no-edit", "-m", "merge main", "main")
            line = self._git(repo, "rev-list", "--first-parent", "HEAD").stdout.split()
            for name in ("v0.1.0-alpha.1", "v0.1.0-alpha.2"):
                commit = self._git(repo, "rev-parse", f"{name}^{{commit}}").stdout.strip()
                self.assertNotIn(commit, line, "both tags must sit off the first-parent line")
                self.assertIn(commit, self._git(repo, "rev-list", line[0]).stdout.split(),
                              "both tags must arrive at the same line commit")
            proc = self._run(repo)
            self.assertEqual(0, proc.returncode, proc.stdout + proc.stderr)
            self.assertIn("latest=v0.1.0-alpha.2", proc.stdout)


if __name__ == "__main__":
    sys.exit(main())
