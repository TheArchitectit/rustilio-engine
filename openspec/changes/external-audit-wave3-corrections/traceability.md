# Traceability

This package adds no scenario id and changes no requirement; it repairs gate
inputs that already exist. Each row names the external finding, the artifact
it changes, and the disposition.

| Finding | Artifact | Change | Evidence |
| --- | --- | --- | --- |
| AUD-04 (product-plan validator red) | `openspec/changes/product-evidence/specs/gate-integrity/spec.md` | second scenario for the done-inventory requirement | measured: `python3 -B scripts/check-product-plan.py` exits 0 after the edit, 1 before |
| AUD-05 (PREVENT-DRV-004 inert) | `.guardrails/prevention-rules/pattern-rules.json` | flagless portable pattern | measured: the new prevention test fails naming the rule on the old string, passes after |
| AUD-05 (no gate compiles overlay patterns) | `tests/test_prevention.py` | compile-every-enabled-rule test | measured: red then green, rule_id named |
| AUD-06 (six gitleaks false positives) | `.gitleaks.toml` (new) | path-scoped, digest-classed allowlist | inspected: TOML parse and rule review; tool run `NOT_RUN` (not installed) |
| Audit document itself | `docs/review-2026/external-audit-adjudication-2026-12-26.md` | adjudication record with the two corrections | measured/inspected as labelled there |
| AUD-05 follow-up (DRV-002/DRV-003 inert under Node `RegExp`) | `.guardrails/prevention-rules/pattern-rules.json` | three inline `(?i)` strings rewritten as explicit `[Aa]` classes, allow_note kept | measured: JSON parse OK; `node -e` loop → `compiled_fields=5 failures=0`; node sample loop matches lowercase/MIXED positives and not `verified the checksum` |
| AUD-05 follow-up (gate compiled only Python) | `tests/test_prevention.py` | Node `RegExp` compile of every enabled rule (fail closed without node) plus pinned positive/negative sample tests | measured: `python3 -B -m unittest tests.test_prevention` → `Ran 11 tests` `OK`; `python3 -B tests/test_prevention.py` → PASS gate |
| AUD-06 follow-up (allowlist OR semantics) | `.gitleaks.toml` | `condition = "AND"` on the `[[allowlists]]` table | inspected: `tomllib` parse OK, condition reads `AND`; tool run `NOT_RUN` (gitleaks absent) |
| AUD-05 follow-up (compile check not wired into the gate) | `tests/test_prevention.py` | `run_gate` calls `pattern_rule_gate_errors`: a rule either engine cannot compile fails the gate by name, an unreadable rules file fails closed | measured: with the inline-flag string restored the gate exits 1 naming `PREVENT-DRV-002`; restored tree exits 0 |
| AUD-05 follow-up (sample and negative coverage, engine parity) | `tests/test_prevention.py` | every alternative and boundary pinned in the positive/negative tables, both engines required to agree, four mocked transport failure branches | measured: `Ran 18 tests` `OK`; module 596 lines |
| AUD-05 follow-up (silent-failure registry) | `.guardrails/failure-registry.jsonl` | appended row naming the compile test as its regression (the gate-wiring regression is named in the record's erratum) | measured: gate prints `PASS prevention gate: rows=2 named_tests=2` |
| AUD-05 follow-up (fail-open overlay shape) | `tests/prevention_rules.py`, `tests/test_prevention.py` | a present rules file must carry a non-empty `rules` list of objects; wrong shapes and non-string fields fail closed by name | measured: overlay replaced by `{}` makes the gate exit 1; restored tree exits 0 |
