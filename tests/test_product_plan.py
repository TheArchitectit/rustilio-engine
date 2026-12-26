#!/usr/bin/env python3
"""Tests for scripts/check-product-plan.py using isolated temp fixtures."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
_SPEC = importlib.util.spec_from_file_location(
    "check_product_plan", ROOT / "scripts" / "check-product-plan.py")
plan = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(plan)


def _write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def build_change(root, spec):
    """Write a structurally valid change package for `spec` under `root`."""
    d = root / spec.name
    reqs = [f"{cap} {tag}" for cap in spec.capabilities for tag in ("alpha", "beta")]
    children = ([f"P{spec.phase}.{i}{s}" for i in (1, 2) for s in ("a", "b")]
                if spec.phase is not None else [])
    _write(d / "proposal.md", "# Proposal\n\nSee [design](design.md) and [tasks](tasks.md).\n")
    _write(d / "design.md", "# Design\n\nSee the [sprint plan](sprint-plan.md).\n")
    links = []
    for i, sname in enumerate(spec.sprints):
        rel = f"sprints/{sname}.md"
        if children:
            body = (f"# Sprint\n\n## P{spec.phase}.{i + 1}a — work\n\nGoal.\n\n"
                    f"## P{spec.phase}.{i + 1}b — work\n\nGoal.\n")
        else:
            body = "# Sprint\n\nPortfolio review.\n"
        _write(d / rel, body)
        links.append(f"[{sname}]({rel})")
    _write(d / "sprint-plan.md", "# Sprint plan\n\n" + " ".join(links) + "\n")
    if children:
        tasks = "# Tasks\n\n" + "".join(
            f"## {c} — work\n\n- [ ] {c}.1 Do a thing.\n\n" for c in children)
    else:
        tasks = "# Tasks\n\n- [ ] t1 Do a thing.\n"
    _write(d / "tasks.md", tasks)
    for cap in spec.capabilities:
        text = "## ADDED Requirements\n\n"
        for tag in ("alpha", "beta"):
            text += f"### Requirement: {cap} {tag}\n\nText SHALL do {tag}.\n\n"
            text += f"#### Scenario: {tag} one\n\n- **WHEN** a\n- **THEN** b\n\n"
            text += f"#### Scenario: {tag} two\n\n- **WHEN** c\n- **THEN** d\n\n"
        _write(d / f"specs/{cap}/spec.md", text)
    trace = ("# Traceability\n\n| Requirement | Sprint | Tasks | Evidence | Gap |\n"
             "| --- | --- | --- | --- | --- |\n")
    for k, name in enumerate(reqs):
        if children:
            child = children[k % len(children)]
            sname = spec.sprints[int(child[3]) - 1]
            link = f"[{child}](sprints/{sname}.md#{plan._slug(child + ' — work')})"
        else:
            link = "01-portfolio-review"
        trace += f"| {name} | {link} | 1 | planned | open |\n"
    _write(d / "traceability.md", trace)
    return d


class ValidationTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = Path(self._tmp.name)
        self.spec = plan.PLAN["product-core"]
        self.dir = build_change(self.root, self.spec)

    def findings(self):
        return plan.validate_change(self.dir, self.spec)

    def assert_code(self, code):
        self.assertIn(code, {f.code for f in self.findings()}, self.findings())

    def edit(self, rel, old, new):
        path = self.dir / rel
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text)
        path.write_text(text.replace(old, new, 1), encoding="utf-8")

    def test_clean_fixture_has_no_errors(self):
        self.assertEqual([], [f for f in self.findings() if f.level == "error"])

    def test_checked_task_rejected(self):
        self.edit("tasks.md", "- [ ]", "- [x]")
        self.assert_code("TASK_CHECKED")

    def test_indented_checked_task_rejected(self):
        self.edit("tasks.md", "- [ ] P1.1a.1", "  - [x] P1.1a.1")
        self.assert_code("TASK_CHECKED")

    def test_audited_subsprint_can_check_its_tasks(self):
        self.edit(
            "tasks.md",
            "## P1.1a — work\n\n",
            "## P1.1a — work\n\n"
            "**Audited sub-sprint acceptance:** P1.1a at "
            "`0123456789abcdef0123456789abcdef01234567`.\n\n",
        )
        self.edit("tasks.md", "- [ ]", "- [x]")
        self.assertEqual([], [f for f in self.findings() if f.level == "error"])

    def test_attestation_does_not_cover_another_subsprint(self):
        self.edit(
            "tasks.md",
            "## P1.1a — work\n\n",
            "## P1.1a — work\n\n"
            "**Audited sub-sprint acceptance:** P1.1a at "
            "`0123456789abcdef0123456789abcdef01234567`.\n\n",
        )
        self.edit("tasks.md", "- [ ]", "- [x]")
        self.edit("tasks.md", "- [ ] P1.2a.1", "- [x] P1.2a.1")
        self.assert_code("TASK_CHECKED")

    def test_misplaced_attestation_does_not_cover_its_named_subsprint(self):
        self.edit(
            "tasks.md",
            "## P1.1b — work\n\n",
            "## P1.1b — work\n\n"
            "**Audited sub-sprint acceptance:** P1.1a at "
            "`0123456789abcdef0123456789abcdef01234567`.\n\n",
        )
        self.edit("tasks.md", "- [ ]", "- [x]")
        self.assert_code("TASK_CHECKED")
        self.assert_code("TASK_ACCEPTANCE_SCOPE")

    def test_requirement_without_shall_rejected(self):
        self.edit("specs/artifact-lifecycle/spec.md", "SHALL", "must")
        self.assert_code("REQ_NO_SHALL")

    def test_shall_only_in_inline_example_rejected(self):
        self.edit("specs/artifact-lifecycle/spec.md",
                  "Text SHALL do alpha.", "As in `SHALL`, do alpha.")
        self.assert_code("REQ_NO_SHALL")

    def test_shall_substring_rejected(self):
        self.edit("specs/artifact-lifecycle/spec.md",
                  "Text SHALL do alpha.", "Text SHALLOW do alpha.")
        self.assert_code("REQ_NO_SHALL")

    def test_shall_only_in_fenced_example_rejected(self):
        self.edit("specs/artifact-lifecycle/spec.md",
                  "Text SHALL do alpha.", "```\nSHALL\n```\ndo alpha.")
        self.assert_code("REQ_NO_SHALL")

    def test_requirement_needs_two_scenarios(self):
        self.edit("specs/artifact-lifecycle/spec.md", "#### Scenario:", "#### Case:")
        self.assert_code("REQ_FEW_SCENARIOS")

    def test_scenario_needs_when_and_then(self):
        self.edit("specs/artifact-lifecycle/spec.md", "**THEN**", "**AND**")
        self.assert_code("SCENARIO_INCOMPLETE")

    def test_missing_added_requirements_heading(self):
        self.edit("specs/artifact-lifecycle/spec.md", "## ADDED Requirements", "## Scope")
        self.assert_code("NO_ADDED_HEADING")

    def test_single_requirement_spec_rejected(self):
        _write(self.dir / "specs/artifact-lifecycle/spec.md",
               "## ADDED Requirements\n\n### Requirement: only one\n\nIt SHALL exist.\n\n"
               "#### Scenario: one\n- **WHEN** a\n- **THEN** b\n\n"
               "#### Scenario: two\n- **WHEN** c\n- **THEN** d\n")
        self.assert_code("FEW_REQUIREMENTS")

    def test_missing_spec_file_reported(self):
        (self.dir / "specs/graph-state/spec.md").unlink()
        self.assert_code("MISSING_SPEC")

    def test_missing_sprint_file_reported(self):
        (self.dir / "sprints/02-graph-state.md").unlink()
        self.assert_code("MISSING_SPRINT")

    def test_sprint_missing_child_id(self):
        self.edit("sprints/02-graph-state.md", "## P1.2b", "### P1.2b")
        self.assert_code("SPRINT_MISSING_CHILD")

    def test_unexpected_child_rejected_even_if_traced(self):
        self.edit("sprints/02-graph-state.md", "## P1.2b", "## P1.9a\n\n## P1.2b")
        self.edit("traceability.md", "graph-state beta", "graph-state beta P1.9a")
        self.assert_code("UNEXPECTED_CHILD")

    def test_traceability_missing_requirement(self):
        self.edit("traceability.md", "graph-state beta", "graph-state other")
        self.assert_code("TRACE_MISSING_REQ")

    def test_orphaned_child_reference(self):
        self.edit("traceability.md", "graph-state beta", "graph-state beta P1.9a")
        self.assert_code("ORPHAN_REF")

    def test_defined_child_never_referenced(self):
        self.edit("traceability.md", "P1.2b", "P1.2a")
        self.assert_code("ORPHAN_CHILD")

    def test_broken_local_link(self):
        self.edit("proposal.md", "(design.md)", "(design-missing.md)")
        self.assert_code("BROKEN_LINK")

    def test_broken_local_anchor(self):
        self.edit("traceability.md", f"#{plan._slug('P1.1a — work')}", "#missing-anchor")
        self.assert_code("BROKEN_ANCHOR")

    def test_missing_required_file(self):
        (self.dir / "design.md").unlink()
        self.assert_code("MISSING_FILE")

    def test_partial_tree_reports_without_crashing(self):
        partial = self.root / "product-core-partial"
        _write(partial / "proposal.md", "# Proposal\n")
        findings = plan.validate_change(partial, self.spec)
        self.assertIsInstance(findings, list)
        self.assertIn("MISSING_FILE", {f.code for f in findings})


class CrossPackageTests(unittest.TestCase):
    """A traceability ref may name a child in the expected sibling brief."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = Path(self._tmp.name)
        self.spec = plan.PLAN["product-core"]
        self.dir = build_change(self.root, self.spec)
        self.peer = build_change(self.root, plan.PLAN["product-measurement"])

    def findings(self):
        return plan.validate_change(self.dir, self.spec)

    def codes(self):
        return {f.code for f in self.findings()}

    def edit(self, path, old, new):
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text)
        path.write_text(text.replace(old, new, 1), encoding="utf-8")

    def add_foreign(self, ref="P3.2a"):
        self.edit(self.dir / "traceability.md", "graph-state beta",
                  f"graph-state beta {ref}")

    def test_foreign_child_resolves_cleanly(self):
        self.add_foreign()
        self.assertEqual([], [f for f in self.findings() if f.level == "error"],
                         self.findings())

    def test_nonexistent_foreign_child_rejected(self):
        self.add_foreign("P3.9a")
        self.assertIn("ORPHAN_REF", self.codes())

    def test_unknown_phase_rejected(self):
        self.add_foreign("P9.1a")
        self.assertIn("ORPHAN_REF", self.codes())

    def test_missing_foreign_brief_rejected(self):
        self.add_foreign()
        (self.peer / "sprints/02-resource-accounting.md").unlink()
        self.assertIn("FOREIGN_MISSING", self.codes())

    def test_wrong_phase_heading_rejected(self):
        self.add_foreign()
        self.edit(self.peer / "sprints/02-resource-accounting.md",
                  "## P3.2a", "## P4.2a")
        self.assertIn("FOREIGN_PHASE", self.codes())

    def test_foreign_ref_is_not_local_coverage(self):
        self.edit(self.dir / "traceability.md", "P1.2b", "P3.2a")
        findings = self.findings()
        self.assertIn("ORPHAN_CHILD", {f.code for f in findings})
        self.assertNotIn("ORPHAN_REF", {f.code for f in findings}, findings)


class DiscoveryTests(unittest.TestCase):
    def test_all_planned_changes_are_clean(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for spec in plan.PLAN.values():
                build_change(root, spec)
            self.assertEqual([], [f for f in plan.validate_all(root) if f.level == "error"])

    def test_missing_change_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertIn("MISSING_CHANGE", {f.code for f in plan.validate_all(Path(tmp))})


if __name__ == "__main__":
    unittest.main()
