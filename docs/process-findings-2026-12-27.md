# Process findings — 2026-12-27

The detailed failure registry lives in the gitignored `infra-info` drop
(`failure-registry.md`); this is the sanitized tracked record. Entries here are
PROCESS findings — they carry no regression test and therefore do not belong in
`.guardrails/failure-registry.jsonl`, the regression-gate input whose schema
requires `FAIL-` ids, `evidence`, `spec_path` and a resolvable `regression_test`
(the 2026-12-27 prevention-gate work made that strict). PROC-08..10 predate the
strict schema and sit in its frozen legacy window with `FAIL-PROC-*` corrections;
PROC-11 was appended after the freeze and is recorded here instead.

{
 "failure_id": "PROC-11",
 "timestamp": "2026-12-27T22:55:00Z",
 "category": "process",
 "severity": "high",
 "error_message": "three fix commits claimed findings fixed when the fixes were not on disk: two patterns missed their targets and one edit verified an in-memory string without writing the file",
 "root_cause": "the fix-commit message was written from the edit script's echo rather than from a read-back of the file; assertions ran on the edited string in memory, not on the written file",
 "affected_files": [
  "openspec/changes/product-measurement/contracts/measurement-contract.md",
  "openspec/changes/product-measurement/resource-contract.md",
  "openspec/changes/product-evidence/decisions.md"
 ],
 "fix_commit": "pending",
 "regression_pattern": "fix commit message claims verification that ran on in-memory state or on a missed pattern",
 "prevention_rule": "write the file first; every fix assertion re-reads the file from disk; the commit message is written only after the on-disk assertions pass; a verification claim names what was read back",
 "status": "resolved",
 "updated_at": "2026-12-27T22:55:00Z"
}

The regression class PROC-11 names — fix commits claiming findings that were
not fixed on disk — is recorded in the regression registry as `FAIL-FIX-CLAIM`
with `ProcessRuleTests.test_fix_verification` guarding the prevention rule.

## The schema gap and the owner's repair decision (2026-12-27)

The strict registry schema freezes a legacy prefix and requires every later row
to be born valid, while the pairwise append-only audit forbids editing committed
bytes. Together those leave no repair path for a misfiled post-freeze row: the
row cannot be corrected in place, and removing it is itself a rewrite the audit
records forever. That is a process gap.

The owner (delegated by the human) chose the repair that preserves every
reference: the misfiled row's content moves here (nothing lost), and the
history audit window is re-anchored at the restructure commit
(`ec03e4251473f5a83dc312bf87533804390a40f6`) in `tests/test_prevention.py`.
Append-only remains enforced from that anchor forward. The rejected alternative
was repairing public history: it would rewrite SHAs the slice-ledger events
cite and force-push a shared branch.

The regression class the misfiled row named — fix commits claiming findings that
were not fixed on disk — is recorded in the regression registry as
`FAIL-FIX-CLAIM`, guarded by `ProcessRuleTests.test_fix_verification`.
