# Traceability

Requirement names below are the exact headings in
[specs/test-evidence/spec.md](specs/test-evidence/spec.md). Task IDs refer to
[tasks.md](tasks.md). Every status here is a plan state, not a result.

| Requirement (exact heading) | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- |
| Accepted behavior names the tests executed at the accepted commit | 1.1, 2.1, 2.3 | `scripts/slice_partitions.py` evidence parser and resolver; `LedgerTest.test_accept_takes_a_record_that_names_both_legs`, `...test_accept_refuses_a_test_absent_from_the_tree`, `...test_accept_refuses_a_selector_absent_from_its_file` | No row; the named tests are the executed evidence, and this change's own record names them |
| Behavior that was not executed stays unclaimed and tracked | 1.1, 3.1 | this change's [findings.md](findings.md): F1, F2, F3 with owner, label, revision, command and resolution criteria | F1 unproven served-row join key (owner `work/2026-12-31-reqid-join`); F2 single-merge release-arrival collapse (owner `work/2026-12-31-n1-merge`); F3 test suites above the size cap. None is fixed here |
| The rule authorizes supervised GPU tests and nothing more | 1.1, 1.2 | normative text in this spec, `CONTRIBUTING.md` and `CLAUDE.md`; this package takes no driver, module, reset, reboot or qualification action | The qualification and hardware rows stay NOT_RUN under their own existing holds, unchanged by this package |
| GPU-executed evidence is the second mandatory leg | 1.1, 2.2 | `LedgerTest.test_accept_without_gpu_tests_is_refused`, `...test_accept_refuses_a_cpu_test_file_as_the_gpu_leg`, `...test_accept_refuses_a_gpu_row_the_runner_does_not_emit`, `...test_accept_refuses_a_gpu_result_for_another_commit`, `...test_accept_takes_a_gpu_result_for_an_ancestor_commit`, `...test_accept_refuses_a_gpu_result_for_a_non_ancestor_commit`, `...test_accept_takes_a_dynamic_fixture_row_the_runner_lists`, `...test_accept_refuses_a_bare_substring_as_a_gpu_row`, `...test_accept_refuses_a_family_leaf_the_runner_does_not_list`, `...test_accept_refuses_a_family_whose_list_cannot_be_parsed`, `...test_accept_refuses_a_malformed_section_line_without_a_traceback`, `EvidenceBoundary.test_a_malformed_section_reports_a_finding_instead_of_crashing`, `...test_accept_takes_an_emitted_gpu_row_by_its_whole_name`, and the two bound forms in `scripts/slice_partitions.py` | F4: no GPU battery has run at this change's landings, so its own leg is a tracked open row with the lead as owner, never a claim |
| Acceptance fails closed on the named tests | 1.1, 2.1, 2.4, 2.5 | `LedgerTest.test_accept_without_named_tests_is_refused`, `...test_removing_the_enforcement_reddens_the_negative_tests`, `...test_dropping_the_gpu_leg_reddens_its_negative_test`, `...test_there_is_no_bypass_switch`, `EvidenceBoundary.test_an_earlier_acceptance_is_grandfathered`, `...test_an_acceptance_from_the_rule_onward_is_reported` | Acceptances recorded before the rule landed are grandfathered by design; no accepted partition is reddened |

The three findings above are a blocking note, not a waiver: they are open, owned
and unclaimed. This package claims no device qualification, no model result and
no release.
