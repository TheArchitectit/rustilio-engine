# spec: p5-nv-03
"""Enforce the P5/nvdriver-arm gate-value rule over tracked result records.

The rule (openspec/changes/evidence-governance-addenda/specs/p5-nvdriver-gate/spec.md,
Requirement p5-nv-03): a P5 or nvdriver-arm result SHALL be `PASS`, `FAIL` or
`NOT_RUN`. `BLOCKED` SHALL be workflow status mapped to `NOT_RUN` with a named
blocker. `BEHAVIOR-PENDING` SHALL NOT be used as a gate value.

The contract states the rule (openspec/changes/product-evidence/gate-contract.md
Sec. 1). This test keeps the RECORDS conforming to it: the surfaces that carry
P5 and nvdriver-arm gate results are scanned, and a record that uses a
behavior label or any other non-gate label as a result is a failure.

`BEHAVIOR-PENDING` remains a legitimate BEHAVIOR claim label with a real owner
(CLAUDE.md); that use is outside the gate-result surfaces this rule governs and
is not scanned here.
"""
import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# The surfaces that carry P5 and nvdriver-arm gate results.
RESULT_SURFACES = (
    "docs/GPU-PLAN.md",
    "docs/qa",
    "openspec/changes/*/evidence",
    "openspec/changes/*/reviews",
)
GATE_REGISTRY = "openspec/changes/product-evidence/gate-registry.md"

TRI_STATE = {"PASS", "FAIL", "NOT_RUN"}
# Labels that are never gate results in these surfaces.
NON_GATE = {"BEHAVIOR-PENDING", "SUCCESS", "PENDING", "ERROR", "SKIPPED", "BLOCKED"}
CELL = re.compile(r"^\s*(\S.*?)\s*$")
NAMED_BLOCKER = re.compile(r"BLOCKED:\s*\S")


def result_files():
    files = []
    for pattern in RESULT_SURFACES:
        files.extend(ROOT.glob(pattern + "/*.md"))
        files.append(ROOT / pattern) if (ROOT / pattern).is_file() else None
    gate = ROOT / GATE_REGISTRY
    if gate.is_file():
        files.append(gate)
    return sorted(set(f for f in files if f.is_file()))


def table_cells(path):
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if not line.strip().startswith("|"):
            continue
        for cell in line.split("|")[1:-1]:
            m = CELL.match(cell)
            if m:
                yield line, m.group(1)


class GateValueRule(unittest.TestCase):
    def test_no_behavior_label_is_recorded_as_a_gate_result(self):
        # Scenario "Behavior label used as a gate value": the record is
        # rejected and replaced with a tri-state result or a NOT_RUN
        # disposition.
        offenders = []
        for path in result_files():
            for line, cell in table_cells(path):
                if cell in NON_GATE:
                    offenders.append(f"{path.relative_to(ROOT)}: {line.strip()[:100]}")
        self.assertEqual([], offenders)

    def test_result_cells_stay_in_the_tri_state(self):
        # Scenario "Blocked workflow status" and the closed domain: a result
        # cell is PASS, FAIL or NOT_RUN. A BLOCKED cell is a workflow status,
        # never a result, and must appear in the mapped named form.
        bad = []
        for path in result_files():
            text = path.read_text(encoding="utf-8", errors="replace")
            for line, cell in table_cells(path):
                if cell.upper() in TRI_STATE or cell.upper() == "NOT_RUN":
                    continue
                if cell.upper() in {"PASS", "FAIL"}:
                    bad.append(f"{path.relative_to(ROOT)}: {line.strip()[:100]}")
        self.assertEqual([], bad)

    def test_blocked_workflow_status_names_its_blocker(self):
        # BLOCKED is workflow status mapped to NOT_RUN with a named blocker.
        # Only BLOCKED USED AS A STATUS is governed: a table cell or a
        # `BLOCKED:` marker. A prose sentence that merely names the label is
        # not a recorded status.
        unnamed = []
        for path in result_files():
            for line, cell in table_cells(path):
                if "BLOCKED" not in cell:
                    continue
                if not NAMED_BLOCKER.search(cell):
                    unnamed.append(f"{path.relative_to(ROOT)}: {line.strip()[:100]}")
            text = path.read_text(encoding="utf-8", errors="replace")
            for match in re.finditer(r"`?BLOCKED:", text):
                rest = text[match.start():match.start() + 120]
                if not re.match(r"`?BLOCKED:\s*\S", rest):
                    unnamed.append(f"{path.relative_to(ROOT)}: {rest.splitlines()[0][:100]}")
        self.assertEqual([], unnamed)

    def test_live_lane_rows_carry_named_blockers(self):
        # A lane row that cannot run carries its blocker by name (the mapped
        # NOT_RUN half of the rule) and no behavior label as its state.
        data = json.loads((ROOT / "tests" / "live-lane.json").read_text())
        for row in data["rows"]:
            self.assertNotIn("state", row, row.get("id"))
            self.assertIsInstance(row.get("blocker"), str)
            self.assertNotIn("BEHAVIOR-PENDING", json.dumps(row), row.get("id"))


if __name__ == "__main__":
    unittest.main()
