# Tasks

No box is checked. The post-commit independent audit owns every tick.

## Product-plan validator (AUD-04)

- [ ] Add the overlay-present scenario to the requirement "The definition of done counts tracked gate inputs only" in `openspec/changes/product-evidence/specs/gate-integrity/spec.md`: an overlay run that is present is local supplementary evidence, outside the definition-of-done inventory, and cannot upgrade a tracked `NOT_RUN` or `FAIL`. Evidence needed: inspected.

## Prevention rule (AUD-05)

- [ ] Replace the `PREVENT-DRV-004` pattern with the flagless portable form `-----BEGIN [A-Z ]*PRIVATE KEY-----|\b[Aa][Kk][Ii][Aa][0-9A-Z]{16}\b`. Evidence needed: measured (`re.compile` succeeds; the new prevention test is red on the old string and green on this one).
- [ ] Add a test to `tests/test_prevention.py` that compiles `pattern` and `forbidden_context` for every enabled rule in `.guardrails/prevention-rules/pattern-rules.json` and names the failing `rule_id`. Evidence needed: measured (fails naming PREVENT-DRV-004 before the fix, passes after).

## Secret scan (AUD-06)

- [ ] Add a root `.gitleaks.toml` extending the default rules, with allowlist entries scoped to `scripts/qwen36-chat-oracle.py`, `scripts/qwen36-head-oracle.py`, `scripts/smollm2-oracle.py` and `scripts/bench-smollm2-cpu.sh` that match only the 64-lowercase-hex digest class. Evidence needed: inspected (TOML parse and rule review); the tool run stays `NOT_RUN` — gitleaks is not installed (gate #3 blocker).

## Registration and rebuild

- [ ] Register `external-audit-wave3-corrections` in the `openspec/SPRINTS.md` active-changes table and add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`. Evidence needed: inspected.
- [ ] Regenerate `openspec/INDEX.md` and confirm `python3 -B scripts/check-product-plan.py` exits 0. Evidence needed: measured.

## Validation

- [ ] `python3 -B tests/test_prevention.py` and the new test pass together. Evidence needed: measured.
- [ ] `python3 -B tests/test_release.py` unchanged and green (window still under the limit). Evidence needed: measured.

## Notes

No Rust, no cargo, no device, driver, model or download action; PR #4 is not
merged or commented on. This wave does not remove the AUD-03, AUD-07/AUD-12 or
AUD-10 work from their owners.
