# Execution plan — test evidence discipline

This queue defines the tested-before-done rule, its acceptance enforcement and
the named tests that are its own evidence. The boxes stay unchecked because each
needs its named evidence at a reviewed head, not because the artifacts are
absent; the independent post-commit audit owns every tick.

## T — The rule and its capability delta

- [ ] 1.1 Add the `test-evidence` capability delta with four requirements: named
  executed tests at the accepted commit, unexecuted behavior unclaimable and
  tracked, no implicit device/driver/model authority, and fail-closed acceptance.
  Evidence: `openspec/changes/test-evidence-discipline/specs/test-evidence/spec.md`
  and `openspec validate test-evidence-discipline --strict`.
- [ ] 1.2 State the same rule for people: a "Tested before done" section in
  `CONTRIBUTING.md` and a bullet under CLAUDE.md's "Evidence and documentation".
  Evidence: both paths at this commit.

## E — Enforcement in the acceptance gate

- [ ] 2.1 Parse a `Tests executed:` section from the acceptance records and
  resolve every entry in the accepted tree, refusing a missing section, an absent
  file or an absent selector. Evidence: `LedgerTest.test_accept_without_named_tests_is_refused`,
  `test_accept_refuses_a_test_absent_from_the_tree`,
  `test_accept_refuses_a_selector_absent_from_its_file`.
- [ ] 2.2 Keep the passing path working for a record that names real tests.
  Evidence: `LedgerTest.test_accept_takes_a_record_that_names_real_tests`.
- [ ] 2.3 Report an accepted partition that names no test as a `[claim-ledger]`
  finding from the rule onward, and never red an earlier acceptance. Evidence:
  `EvidenceBoundary.test_an_earlier_acceptance_is_grandfathered`,
  `EvidenceBoundary.test_an_acceptance_from_the_rule_onward_is_reported`.
- [ ] 2.4 Prove the negative test measures the enforcement, and that no bypass
  switch exists. Evidence: `LedgerTest.test_removing_the_enforcement_reddens_the_negative_test`,
  `LedgerTest.test_there_is_no_bypass_switch`.

## F — Owned findings for the known gaps

- [ ] 3.1 Record the three open gaps with owner, label, revision and resolution
  criteria in this change's `findings.md`, and carry them in the traceability
  table. Evidence: `openspec/changes/test-evidence-discipline/findings.md`.

## G — Gates at the handoff head

- [ ] 4.1 `cargo fmt`, `cargo test`, the all-features suite, Clippy, the Python
  suites and the floors pass at the handed-off commit. Evidence: the recorded
  commands and their summary lines.
- [ ] 4.2 `python3 -B .devgate/scripts/gen-checksums.py verify --repo .` passes
  after the gate script's digest is regenerated, and
  `python3 -B scripts/slice_partitions.py --registry-ref HEAD check` reports the
  grandfathered ledger clean. Evidence: both gate lines.
