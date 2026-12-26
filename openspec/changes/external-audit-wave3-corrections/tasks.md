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

## Follow-up: the two driver rules inline (?i) had silenced (2026-12-26)

- [ ] Rewrite only the three `PREVENT-DRV-002` `pattern`, `PREVENT-DRV-002` `forbidden_context` and `PREVENT-DRV-003` `pattern` strings in `.guardrails/prevention-rules/pattern-rules.json` from inline `(?i)` to explicit `[Aa]` classes (the flagless form `PREVENT-DRV-004` already carries), preserving every alternative, word boundary and the allow_note. Evidence needed: measured.
- [ ] Extend `rule_regex_errors()` in `tests/test_prevention.py` so every enabled `pattern`/`forbidden_context` rule is also compiled with Node's `RegExp` through `subprocess` (fail closed when node is absent, keeping the Python compile), and pin the rewritten alternatives plus lowercase and MIXED-case samples with a negative sample. Evidence needed: measured.
- [ ] Add `condition = "AND"` to the `.gitleaks.toml` `[[allowlists]]` table so the 64-hex regex AND the path glob must both match. Evidence needed: inspected; the gitleaks run stays `NOT_RUN` (binary absent).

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
- 2026-12-26 — dead-driver-rule correction (role agent; no box above is
  ticked — the commit is not landed and the post-commit audit owns ticks). A
  rule `pattern` carrying inline `(?i)` throws `Invalid group` in Node's
  `RegExp`, and `guardrails-scan.mjs` swallows the compile error in its
  per-line `catch`, so `PREVENT-DRV-002` and `PREVENT-DRV-003` were silently
  inert; Python `re.compile` accepts `(?i)`, so this suite stayed green.
  Rewrote only the three strings to the same case-expanded alternatives:
  DRV-002 `pattern` `(?i)\b(fully supported|…)\b` → `\b([Ff][Uu][Ll][Ll][Yy]
  [Ss]…|…)\b`; DRV-002 `forbidden_context` `(?i)(NOT[ _]RUN|…)` →
  `([Nn][Oo][Tt][ _][Rr][Uu][Nn]|…)`; DRV-003 `pattern`
  `(?i)(nvidia-installer|…)` → `([Nn][Vv][Ii][Dd][Ii][Aa]-…|…)`, allow_note
  kept. Evidence measured on the working tree off
  `c8c7bc9d59ddc2d803cfdadebddc32e978d1a1d3`: JSON parse OK; a node loop over
  the rule file reports `compiled_fields=5 failures=0`; node sample loop
  matches every positive sample including lowercase and MIXED-case variants
  and reports no match for `verified the checksum`; `python3 -B
  tests/test_prevention.py` prints `PASS prevention gate: rows=1
  named_tests=1 registry=AIGGP append_only=clean`; `python3 -B -m unittest
  tests.test_prevention` reports `Ran 11 tests` `OK` (pytest is absent on this
  host); `python3 -B -c 'import tomllib; tomllib.load(open(".gitleaks.toml",
  "rb"))'` parses and the allowlist reads `condition = "AND"`. gitleaks is NOT
  installed, so its verification is `NOT_RUN` and no gitleaks run is claimed.
  Predecessors cited in full: external-audit commit
  `4a0b1b56b0403ec96582bc88dd96582afcee4ea9`, post-commit audit
  `b0ea8a6bf6d6fc1b77a102087db1ad1ab83dcee8`.
