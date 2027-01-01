# Execution plan — test evidence discipline

This queue defines the tested-before-done rule, its acceptance enforcement and
the named tests that are its own evidence. The boxes stay unchecked because each
needs its named evidence at a reviewed head, not because the artifacts are
absent; the independent post-commit audit owns every tick.

## T — The rule and its capability delta

- [ ] 1.1 Add the `test-evidence` capability delta with five requirements: both
  executed-test legs at the accepted commit, unexecuted behavior unclaimable and
  tracked, supervised GPU tests authorized and nothing more, the GPU leg, and
  fail-closed acceptance. Evidence:
  `openspec/changes/test-evidence-discipline/specs/test-evidence/spec.md` and
  `openspec validate test-evidence-discipline --strict`.
- [ ] 1.2 State the same rule for people: a "Tested before done" section in
  `CONTRIBUTING.md` and a bullet under CLAUDE.md's "Evidence and documentation".
  Evidence: both paths at this commit.

## E — Enforcement in the acceptance gate

- [ ] 2.1 Parse both sections from the acceptance records and resolve every entry
  in the accepted tree, refusing a missing section, an absent file or an absent
  selector. Evidence: `LedgerTest.test_accept_without_named_tests_is_refused`,
  `test_accept_refuses_a_test_absent_from_the_tree`,
  `test_accept_refuses_a_selector_absent_from_its_file`.
- [ ] 2.2 Require the GPU leg in its two bound forms and refuse anything else.
  Evidence: `LedgerTest.test_accept_without_gpu_tests_is_refused`,
  `test_accept_refuses_a_cpu_test_file_as_the_gpu_leg`,
  `test_accept_refuses_a_gpu_row_the_runner_does_not_emit`,
  `test_accept_refuses_a_gpu_result_for_another_commit`,
  `test_accept_takes_a_gpu_result_for_an_ancestor_commit`,
  `test_accept_refuses_a_gpu_result_for_a_non_ancestor_commit`,
  `test_accept_takes_a_dynamic_fixture_row_the_runner_lists`,
  `test_accept_refuses_a_dynamic_fixture_row_the_runner_lists_nowhere`,
  `test_accept_refuses_a_family_leaf_the_runner_does_not_list`,
  `test_accept_refuses_a_family_whose_list_cannot_be_parsed`,
  `test_accept_refuses_a_malformed_section_line_without_a_traceback`,
  `test_accept_refuses_a_bare_substring_as_a_gpu_row`,
  `test_accept_takes_an_emitted_gpu_row_by_its_whole_name`,
  `EvidenceBoundary.test_adjacent_headings_terminate_the_section`.
- [ ] 2.3 Keep the passing path working for a record that names both legs.
  Evidence: `LedgerTest.test_accept_takes_a_record_that_names_both_legs`.
- [ ] 2.4 Report an accepted partition missing a leg as a `[claim-ledger]`
  finding from the rule onward, and never red an earlier acceptance. Evidence:
  `EvidenceBoundary.test_an_earlier_acceptance_is_grandfathered` (a later event
  does not redden it), `EvidenceBoundary.test_an_acceptance_from_the_rule_onward_is_reported`.
- [ ] 2.5 Prove each negative test measures its own enforcement line, and that no
  bypass switch exists. Evidence:
  `LedgerTest.test_removing_the_enforcement_reddens_the_negative_tests`,
  `LedgerTest.test_dropping_the_gpu_leg_reddens_its_negative_test`,
  `LedgerTest.test_dropping_the_gpu_entry_rule_reddens_its_negative_test`,
  `LedgerTest.test_reverting_the_row_anchoring_reddens_the_substring_test`,
  `LedgerTest.test_reverting_the_ancestor_check_reddens_its_negative`,
  `LedgerTest.test_restoring_word_matching_reddens_the_family_refusals`,
  `LedgerTest.test_there_is_no_bypass_switch`.

## F — Owned findings for the known gaps

- [ ] 3.1 Record the three open gaps with owner, label, revision and resolution
  criteria in this change's `findings.md`, naming the owner branches for F1 and
  F2, and carry them in the traceability table. Evidence:
  `openspec/changes/test-evidence-discipline/findings.md`.

## G — Gates at the handoff head

- [ ] 4.1 `cargo fmt`, `cargo test`, the all-features suite, Clippy, the Python
  suites and the floors pass at the handed-off commit. Evidence: the recorded
  commands and their summary lines.
- [ ] 4.2 `python3 -B .devgate/scripts/gen-checksums.py verify --repo .` passes
  after the gate script's digest is regenerated, and
  `python3 -B scripts/slice_partitions.py --registry-ref HEAD check` reports the
  grandfathered ledger clean. Evidence: both gate lines.
