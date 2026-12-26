# Tasks

All eight boxes are checked by the post-commit independent audit of `b0ea8a6`.

## Product-plan validator (AUD-04)

- [x] Add the overlay-present scenario to the requirement "The definition of done counts tracked gate inputs only" in `openspec/changes/product-evidence/specs/gate-integrity/spec.md`: an overlay run that is present is local supplementary evidence, outside the definition-of-done inventory, and cannot upgrade a tracked `NOT_RUN` or `FAIL`. Evidence needed: inspected.

## Prevention rule (AUD-05)

- [x] Replace the `PREVENT-DRV-004` pattern with the flagless portable form `-----BEGIN [A-Z ]*PRIVATE KEY-----|\b[Aa][Kk][Ii][Aa][0-9A-Z]{16}\b`. Evidence needed: measured (`re.compile` succeeds; the new prevention test is red on the old string and green on this one).
- [x] Add a test to `tests/test_prevention.py` that compiles `pattern` and `forbidden_context` for every enabled rule in `.guardrails/prevention-rules/pattern-rules.json` and names the failing `rule_id`. Evidence needed: measured (fails naming PREVENT-DRV-004 before the fix, passes after).

## Secret scan (AUD-06)

- [x] Add a root `.gitleaks.toml` extending the default rules, with allowlist entries scoped to `scripts/qwen36-chat-oracle.py`, `scripts/qwen36-head-oracle.py` and `scripts/smollm2-oracle.py` that match only the 64-lowercase-hex digest class. Evidence needed: inspected (TOML parse and rule review); the tool run stays `NOT_RUN` — gitleaks is not installed (gate #3 blocker). (The audit's fourth cited path, `scripts/bench-smollm2-cpu.sh`, never existed in this history and its entry was removed by the post-commit audit.)

## Registration and rebuild

- [x] Register `external-audit-wave3-corrections` in the `openspec/SPRINTS.md` active-changes table and add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`. Evidence needed: inspected.
- [x] Regenerate `openspec/INDEX.md` and confirm `python3 -B scripts/check-product-plan.py` exits 0. Evidence needed: measured.

## Validation

- [x] `python3 -B tests/test_prevention.py` and the new test pass together. Evidence needed: measured.
- [x] `python3 -B tests/test_release.py` unchanged and green (window still under the limit). Evidence needed: measured.

## Notes

No Rust, no cargo, no device, driver, model or download action; PR #4 is not
merged or commented on. This wave does not remove the AUD-03, AUD-07/AUD-12 or
AUD-10 work from their owners.

- 2026-12-26 — post-commit audit of `b0ea8a6` (single ticks writer; typed
  Sonnet auditor/reviewer/writer agents). Ticked all eight rows: AUD-04
  scenario present and `python3 -B scripts/check-product-plan.py` exit 0
  tree-wide; AUD-05 pattern compiles and the compile-every-enabled-rule test
  is red naming `PREVENT-DRV-004` on the old string and green on the new;
  AUD-06 TOML parses and the tool run stays `NOT_RUN`; registration, INDEX and
  both validation runs green (`test_prevention.py` PASS, `test_release.py` 34
  tests OK). The audit found one false statement this commit introduced: the
  fourth allowlist path `scripts/bench-smollm2-cpu.sh` never existed in this
  repository's history, so its entry, the "four scripts" wording and the
  design sentence were corrected here, and the commit message's matching
  sentence is left as published with this note as the correction. The
  "six findings" count is `UNVERIFIED` while gitleaks is absent. Gates at
  `b0ea8a6`: check-release PASS count=2 limit=5; checksums 77/77; proof gate
  29/62 with the expected 34 failures (ledger restored byte-identical after
  `--build`); spec-index OK; version truth OK; regression check 0 over limit
  and 0 scope gaps; D-REV-1 sweep zero hits.
