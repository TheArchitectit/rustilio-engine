# alpha-releases — spec delta (proposed)

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Release gate runs offline on committed HEAD
<!-- id: alpha-release-discipline-06 -->

The release gate SHALL be a local Python 3.11+ standard-library and Git script at `scripts/check-release.py` that runs without network, cargo, CI, device or service access, and by default SHALL evaluate the committed HEAD tree rather than the working tree. It SHALL refuse to evaluate when tracked files have uncommitted or staged changes, when the repository is shallow, or when the fixed base commit is absent.

#### Scenario: committed HEAD with a clean tracked tree
- **WHEN** the tracked working tree and index match HEAD and the repository has full history
- **THEN** the gate evaluates HEAD and prints the computed release count in its summary

#### Scenario: dirty tracked work
- **WHEN** a tracked file is modified, staged or deleted without a commit
- **THEN** the gate exits nonzero before counting, names the dirty paths and writes no release state

#### Scenario: shallow or missing history
- **WHEN** the repository is shallow or the fixed base object is missing
- **THEN** the gate is blocked with that reason and evaluates no count

No JSON report or set of exit codes beyond PASS and blocked is promised.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-06 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_dirty_worktree_and_index`, `test_shallow_repository` and `test_missing_base` (the gate refuses a dirty tracked tree, a shallow clone and a missing base before counting anything) |

### Requirement: The release gate reports PASS and blocked without writing release state
<!-- id: alpha-release-discipline-07 -->

It SHALL print a human-readable summary, exit 0 on PASS and nonzero when blocked, and write no release state.

#### Scenario: committed HEAD with a clean tracked tree
- **WHEN** the tracked working tree and index match HEAD and the repository has full history
- **THEN** the gate evaluates HEAD and prints the computed release count in its summary

#### Scenario: dirty tracked work
- **WHEN** a tracked file is modified, staged or deleted without a commit
- **THEN** the gate exits nonzero before counting, names the dirty paths and writes no release state

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-07 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_candidate_is_read_only` (candidate mode reports and writes no release state) |

### Requirement: Release cadence counts nonempty first-parent changes
<!-- id: alpha-release-discipline-08 -->

The gate SHALL count only first-parent diffs after the fixed base `c14714639a3c10e298026248d7d398d03fc423d7`, SHALL treat that base as zero releases, SHALL count each merge commit once, and SHALL exclude only commits whose entire change is an automated log-only update under `docs/qa/automated-runs/` or a README change confined to the dedicated release-note section, with everything outside that section byte-identical to the first parent.

#### Scenario: merge commit
- **WHEN** the first-parent walk reaches a merge commit
- **THEN** the merge contributes at most one count and its second-parent line is not walked

#### Scenario: exclusion boundaries
- **WHEN** a commit changes only automated logs under `docs/qa/automated-runs/`, or changes README only inside the dedicated release-note section
- **THEN** it is excluded; when any other path or README text changes in the same commit, the commit is counted

#### Scenario: empty first-parent diff
- **WHEN** a first-parent commit has no non-excluded changed path
- **THEN** it adds nothing to the count

#### Scenario: empty release window
- **WHEN** a release window, including the first one from the base, has no counted change
- **THEN** the gate is blocked rather than accepting a tag with nothing behind it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-08 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_merge_counts_once` and `test_log_only_and_empty_exclusions` (nonempty first-parent changes only, merge counted once, exclusion boundaries) |

### Requirement: Every released window carries at least one counted change
<!-- id: alpha-release-discipline-09 -->

Every release window, including the first, SHALL contain at least one counted change; a candidate release SHALL have a substantive change since the last release.

#### Scenario: empty release window
- **WHEN** a release window, including the first one from the base, has no counted change
- **THEN** the gate is blocked rather than accepting a tag with nothing behind it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-09 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_candidate_needs_substantive_change` (an empty window is not a release) |

### Requirement: The cadence limit fails closed at the threshold
<!-- id: alpha-release-discipline-10 -->

The gate SHALL read the limit from the tracked `scripts/release-policy.json` key `max_changes`, a positive integer with no default and no command-line override; an absent, malformed, boolean or non-positive value SHALL block the gate instead of falling back silently. The limit SHALL block in every mode, including candidate mode: an open window, or a candidate batch, that reaches the limit SHALL be refused, not warned.

#### Scenario: limit reached in the open window
- **WHEN** the current count is at or above `max_changes` and no validated tag closes the window, in default or candidate mode
- **THEN** the gate is blocked and names the count, the limit and the missing release

#### Scenario: candidate over the limit is refused
- **WHEN** a candidate release would sit at or above `max_changes`
- **THEN** the gate refuses the candidate, names the count and the limit, and does not downgrade the refusal to a warning

#### Scenario: release below the limit
- **WHEN** at least one validated release exists and the open count is below the limit
- **THEN** the gate passes and reports the remaining budget

#### Scenario: closed window over the limit is recorded, not passed
- **WHEN** a window already closed by a validated tag contains more counted changes than the limit
- **THEN** the gate records a labelled overdue-recovery notice and leaves every commit object unchanged; the notice documents released history and does not let any pending over-limit batch pass

#### Scenario: no command-line override
- **WHEN** the limit is set, missing or malformed in the policy file
- **THEN** the gate uses that value or blocks; no argument changes it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-10 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_threshold_refused_in_default_and_candidate_modes` and `test_after_tag_window_limit_fails` (the limit fails closed at the threshold in both modes) |

### Requirement: The cadence limit is evaluated for every window
<!-- id: alpha-release-discipline-11 -->

It SHALL evaluate every window, not only the first.

#### Scenario: limit reached in the open window
- **WHEN** the current count is at or above `max_changes` and no validated tag closes the window, in default or candidate mode
- **THEN** the gate is blocked and names the count, the limit and the missing release

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-11 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_release_below_limit_passes_and_reports_remaining_budget`, `test_candidate_audits_prior_releases`, `test_over_limit_candidate_is_refused`, `test_closed_window_over_limit_is_recorded_not_passed` and `test_policy_validation_and_no_cli_override` (every window is evaluated and there is no command-line override) |

### Requirement: A closed over-limit window is recorded without rewriting history
<!-- id: alpha-release-discipline-12 -->

A window already closed by a validated tag is checked, and any over-limit release there is recorded as a labelled overdue-recovery notice, because a released window cannot be rewritten; that notice never lets a pending over-limit batch pass. It SHALL never rebase, reset, amend or rewrite history.

#### Scenario: closed window over the limit is recorded, not passed
- **WHEN** a window already closed by a validated tag contains more counted changes than the limit
- **THEN** the gate records a labelled overdue-recovery notice and leaves every commit object unchanged; the notice documents released history and does not let any pending over-limit batch pass

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-12 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_closed_window_over_limit_is_recorded_not_passed` and `test_closed_window_at_limit_is_not_recovered` (an over-limit window is recorded, never rewritten) |

### Requirement: Alpha identities are contiguous first-parent tags
<!-- id: alpha-release-discipline-13 -->

The gate SHALL accept only local Git tags named `v0.1.0-alpha.N`, numbered from 1 upward by one, on a reviewed point of the main line's ancestry after the base — a first-parent commit, or a merge-brought main-side tip — and reachable from HEAD, each tag's commit a strict descendant of the previous one's. It SHALL reject a gap, duplicate, off-line placement or out-of-order tag, and SHALL validate every tag after the base, not only the latest.

#### Scenario: contiguous tags
- **WHEN** tags `v0.1.0-alpha.1` through `v0.1.0-alpha.N` exist on commits of the main line's ancestry after the base
- **THEN** the gate accepts the sequence, validates every tag and reports the highest as the latest release

#### Scenario: merge-brought tag
- **WHEN** a tag's commit reached HEAD as a merge's second parent through the mandated merge-before-land flow, so it is an ancestor of HEAD but not a first-parent commit
- **THEN** the gate accepts it and measures its window where it arrives on the line, because a release is a reviewed point on the main line's ancestry

#### Scenario: gap, duplicate or off-line tag
- **WHEN** a number is missing, repeated, or attached to a commit outside the main line's ancestry, or a tag's commit is not a strict descendant of the previous tag's commit
- **THEN** the gate is blocked and names the offending tag

#### Scenario: version and plan separation
- **WHEN** the gate validates alpha tags
- **THEN** it requires `Cargo.toml` at HEAD to remain at `0.1.0` and changes no P6 task or gate state

#### Scenario: HEAD matches the latest tag
- **WHEN** at least one validated tag exists
- **THEN** the HEAD README release block equals the latest tagged section; before the first tag it is absent, except in candidate preview

#### Scenario: every tag's release note is validated
- **WHEN** the gate validates a tag after the base, not only the latest
- **THEN** it validates that tag's README release block and requires its Changed text to differ from its first parent and from every earlier release

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-13 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_annotated_tag_passes`, `test_gap_out_of_order_off_line_and_pre_base_tags`, `test_two_releases_in_one_merge_are_accepted_in_order` and `test_one_merge_brought_pair_in_the_wrong_order_is_refused` (contiguous first-parent tags) |

### Requirement: Alpha tag validation reads the complete local tag set
<!-- id: alpha-release-discipline-14 -->

It SHALL read the complete local tag set and SHALL NOT infer or fabricate an absent release; full history and the complete local tag set are prerequisites, and the gate SHALL NOT claim to know a remote tag set.

#### Scenario: contiguous tags
- **WHEN** tags `v0.1.0-alpha.1` through `v0.1.0-alpha.N` exist on first-parent commits after the base
- **THEN** the gate accepts the sequence, validates every tag and reports the highest as the latest release

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-14 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_gap_out_of_order_off_line_and_pre_base_tags` and `test_bad_tag_names_rejected` (validation reads the tag set from git, not a subset; out-of-order and off-line tags are refused) |

### Requirement: Alpha development labels stay separate from the crate version and planning
<!-- id: alpha-release-discipline-15 -->

These development labels SHALL remain separate from the unchanged crate version `0.1.0`, from P6 planning and from any GitHub release.

#### Scenario: version and plan separation
- **WHEN** the gate validates alpha tags
- **THEN** it requires `Cargo.toml` at HEAD to remain at `0.1.0` and changes no P6 task or gate state

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-15 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_cargo_version_stays` (an alpha label never moves the crate version or the plan) |

### Requirement: The HEAD README release block matches the latest tag
<!-- id: alpha-release-discipline-16 -->

At HEAD, the README release block SHALL equal the latest tagged section, or be absent before the first tag, except in candidate preview.

#### Scenario: HEAD matches the latest tag
- **WHEN** at least one validated tag exists
- **THEN** the HEAD README release block equals the latest tagged section; before the first tag it is absent, except in candidate preview

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-16 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_missing_head_readme_fails` and `test_latest_only_layout_and_history_pointer_pass` (the HEAD release block matches the latest tag) |

### Requirement: Each release records a distinct README summary on its tagged commit
<!-- id: alpha-release-discipline-17 -->

The gate SHALL require the tagged commit's README to contain exactly one level 2 heading of the form `## Latest alpha: v0.1.0-alpha.N`, followed by exactly two plain lines `Changed: ...` and `Verify: ...` with a blank line between them so Markdown renders them as separate lines, and SHALL require that section to change against the first parent and to differ from the previous release's summary.

#### Scenario: valid release summary
- **WHEN** the tagged commit adds one matching heading with a nontrivial Changed line, a Verify line and a summary distinct from the previous release
- **THEN** the README check passes for that tag

#### Scenario: placeholder, cosmetic or recycled summary
- **WHEN** the section is unchanged, version-only, a placeholder, or repeats an earlier Changed text
- **THEN** the gate is blocked and names the rejected line

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-17 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_tag_only_release_with_an_inherited_note_is_refused`, `test_changed_copied_from_the_replaced_block_is_refused`, `test_note_introduced_before_the_tag_passes` and `test_note_only_tag_is_not_a_release` (every release carries its own README summary on its tagged commit) |

### Requirement: The README summary check rejects placeholder, cosmetic or recycled text
<!-- id: alpha-release-discipline-18 -->

It SHALL reject placeholder, cosmetic, version-only or recycled text; an automated pass SHALL NOT replace human review.

#### Scenario: placeholder, cosmetic or recycled summary
- **WHEN** the section is unchanged, version-only, a placeholder, or repeats an earlier Changed text
- **THEN** the gate is blocked and names the rejected line

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-18 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_cosmetic_variant_counts_as_reuse`, `test_version_only_placeholder_and_hidden_fields`, `test_fake_heading_in_code_fence_is_ignored` and `test_missing_blank_between_note_fields_fails` (placeholder, cosmetic and recycled summaries are rejected) |

### Requirement: The README carries no release heading before the first tag
<!-- id: alpha-release-discipline-19 -->

Before the first tag the README SHALL contain no release heading.

#### Scenario: no heading before the first release
- **WHEN** no alpha tag exists
- **THEN** the README contains no `## Latest alpha:` heading and the gate reports zero releases

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-19 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_default_rejects_stray_heading_before_first_tag` (no release heading before the first tag) |

### Requirement: Candidate mode validates committed HEAD without writes
<!-- id: alpha-release-discipline-20 -->

The gate SHALL accept `--candidate v0.1.0-alpha.N`, SHALL validate the committed HEAD and a prospective next release section against the count, numbering and README rules, SHALL refuse a candidate at or above the limit rather than warn, SHALL write no file, tag, reference, index or reset, and SHALL report a pass that only permits a separately authorized tagging step. It SHALL promise only exit 0 for a pass and nonzero for a block.

#### Scenario: valid candidate
- **WHEN** HEAD satisfies the count, numbering and README rules for the requested candidate and the count is below the limit
- **THEN** the gate reports the candidate as ready and states that tagging still requires separate authorization

#### Scenario: no writes or implied authorization
- **WHEN** candidate mode runs
- **THEN** the repository refs, index, HEAD, tags and files are byte-identical afterwards and no release is created

#### Scenario: invalid candidate
- **WHEN** the requested candidate is out of sequence, already tagged, at or above the limit, or its README section fails validation
- **THEN** the gate refuses the candidate without writing or tagging

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-20 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_bootstrap_count_and_candidate` and `test_candidate_sequence_rules` (candidate mode validates the committed HEAD and writes nothing) |

### Requirement: Recorded failures are committed append-only in a reviewed change
<!-- id: alpha-release-discipline-21 -->

The gate SHALL NOT write the failure registry. When a real defect is fixed, a maintainer SHALL append one newline-terminated row to the tracked `.guardrails/failure-registry.jsonl` in the same reviewed change as the fix, commit it, and never edit an earlier row.

#### Scenario: the gate never writes the registry
- **WHEN** the release gate runs in default or candidate mode
- **THEN** it makes no registry change, even when it blocks

#### Scenario: new failure recorded
- **WHEN** a maintainer fixes a defect in a reviewed change
- **THEN** one new row with all required fields and a previously unused failure_id is committed, and no earlier byte changes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-21 | PARTIAL | `scripts/check-release.py`, `tests/test_prevention.py` (the registry reader) | `tests/test_prevention_gate.py` `test_edited_registry_history_fails` and `tests/test_prevention.py` `test_merge_brought_release_is_accepted`, `test_record_introduced_before_the_tag_is_accepted` (append-only rows, history protected) |

### Requirement: A recorded failure row uses the AIGGP shape with unique identifiers
<!-- id: alpha-release-discipline-01 -->

Each row SHALL use the AIGGP shape — a unique `FAIL-<id>` `failure_id`, `timestamp`, `category`, `severity`, `error_message`, `root_cause`, `affected_files`, `fix_commit`, `regression_pattern`, `prevention_rule`, `status`, `evidence` and the OpenSpec `spec_path` — plus a `regression_test` naming a local `Class.method` in `tests/test_prevention.py`. Duplicate IDs SHALL be rejected; a recurrence SHALL get a distinct ID linked to the earlier one.

#### Scenario: An append repairs a historical process record
- **WHEN** reading the three nonconforming process records introduced at `81028069ddca348bcc2cfdf5f49523cb7890e273`
- **THEN** preserve every original byte and require exactly one appended, fully validated FAIL record per original, bound by ID and line SHA-256; validate the original with the corrected fields too. No other legacy rows qualify.

#### Scenario: Incomplete correction
- **WHEN** any original changes, a correction is absent, duplicated or not digest-bound, or its named regression fails
- **THEN** the release is blocked, with no edit or deletion of earlier rows

#### Scenario: registry history protected
- **WHEN** the prevention test runs against an existing registry
- **THEN** every earlier byte is unchanged and duplicate failure_ids are rejected

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-01 | PARTIAL | `tests/test_prevention.py` (the registry validator), `scripts/check-release.py` | `tests/test_prevention_gate.py` `test_duplicate_failure_id_rejected`, `test_malformed_category_fails_closed`, `test_affected_files_must_be_a_list`, `test_blank_spec_path_rejected`, `test_vacuous_pattern_rejected` and `test_comment_line_rejected` (the AIGGP row shape and the unique failure_id) |

### Requirement: The release gate runs the prevention test
<!-- id: alpha-release-discipline-02 -->

The gate SHALL run `python3 -B tests/test_prevention.py`, which SHALL fail when a named test is missing, skipped or discovers no tests. The process SHALL follow capture, root cause, OpenSpec scenario, negative test, scoped gate, proof, then review of the next similar change.

#### Scenario: missing or skipped regression test
- **WHEN** a registry row names a test that cannot be loaded, is skipped, or yields zero tests
- **THEN** the gate is blocked

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-02 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_prevention_missing_and_nonzero` (the gate runs the prevention test and blocks when it is missing or non-zero) |

### Requirement: The first recorded failure prevents reactivation
<!-- id: alpha-release-discipline-22 -->

The first registry row SHALL record the alpha-entry observation: an unsafe alternate-driver workflow draft was moved outside active workflows at `461c9ca` and now sits at `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`; the recorded evidence proves only that workflow's location history, not that it could be dispatched.

#### Scenario: moved draft stays inert
- **WHEN** the prevention test checks the workflows directory at HEAD
- **THEN** no workflow file carrying the disabled lane's markers is present and the check passes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-22 | PARTIAL | `scripts/check-release.py` | `tests/test_prevention.py` `test_no_driver_marked_workflow_under_actions` and `test_disabled_template_is_allowed` (the moved draft stays inert at HEAD) |

### Requirement: The lane reactivation check is a static, scoped workflow scan
<!-- id: alpha-release-discipline-03 -->

The named regression SHALL be a static check that scans `.github/workflows/` for any workflow file whose filename or text carries that lane's markers — `nvdriver`, `nvidia_rs` or a GPU-lane label — regardless of trigger, rather than relying on the original filename alone, because a copy can be renamed. The check is scoped to this lane and SHALL NOT claim to catch every unsafe workflow.

#### Scenario: reactivation attempt
- **WHEN** a workflow file carrying the disabled lane's markers is added under `.github/workflows/`, whatever its filename and trigger
- **THEN** the named regression fails and the gate blocks release

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-03 | PARTIAL | `tests/test_prevention.py` (the static workflow scan) | `tests/test_prevention.py` `test_push_triggered_workflow_is_blocked`, `test_renamed_workflow_filename_is_blocked`, `test_marker_without_any_trigger_is_blocked`, `test_unrelated_workflow_is_allowed` and `test_disabled_template_is_allowed` (a renamed copy is caught, an unrelated workflow is not) |

### Requirement: The regression prevents reactivation without claiming a safety fix
<!-- id: alpha-release-discipline-04 -->

The regression SHALL prevent reactivation only and SHALL NOT be reported as fixing the underlying safety defects.

#### Scenario: safety defect remains open
- **WHEN** the prevention test passes
- **THEN** it reports only that reactivation is blocked, and the underlying safety defects remain recorded and unfixed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-04 | PARTIAL | `tests/test_prevention.py` (the static workflow scan) | `tests/test_prevention.py` `test_no_driver_marked_workflow_under_actions` proves the regression blocks reactivation only; the no-safety-fix half of this requirement is a wording rule checked at review and no test asserts it |

### Requirement: Local tooling and tests add no release
<!-- id: alpha-release-discipline-23 -->

This package SHALL cover local tooling, tests and documentation only: the release gate, its tracked policy file, the prevention test, the release guide and the `scripts/check-local.sh` wiring, plus the six OpenSpec files. Its documents SHALL NOT contain private project names, hostnames, usernames or absolute paths.

#### Scenario: tooling-only package
- **WHEN** the package is written
- **THEN** no ref, tag, release, workflow or build output changes

#### Scenario: no external enforcement claim
- **WHEN** the package describes the gate
- **THEN** it states the gate is local and advisory to the tagging decision and claims no remote or third-party enforcement

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-23 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_refuses_cross_repo_script` (the gate refuses a cross-repo script and adds no release) |

### Requirement: Local tooling creates no release and claims no external enforcement
<!-- id: alpha-release-discipline-24 -->

It SHALL NOT create a tag, cut a release, dispatch a workflow, access the network, run cargo or a device, or perform GitHub publication, and SHALL NOT claim external enforcement.

#### Scenario: tooling-only package
- **WHEN** the package is written
- **THEN** no ref, tag, release, workflow or build output changes

#### Scenario: no external enforcement claim
- **WHEN** the package describes the gate
- **THEN** it states the gate is local and advisory to the tagging decision and claims no remote or third-party enforcement

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-24 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_refuses_cross_repo_script` and `test_candidate_is_read_only` (no tag, release or write, and the policy carries no external enforcement claim) |

### Requirement: Current README history is latest-only at every release cut
<!-- id: alpha-release-discipline-25 -->

At every release cut, older per-release README sections SHALL be removed before candidate validation. At committed HEAD, default and candidate modes SHALL reject each visible level-2 `v0.1.0-alpha.N` heading and name its line. This current-HEAD rule SHALL NOT rewrite or retroactively invalidate historical tag snapshots.

#### Scenario: accumulated history at committed HEAD
- **WHEN** committed HEAD contains a visible `## v0.1.0-alpha.N` section alongside the latest record
- **THEN** default mode blocks and names the legacy heading and its line before a new tag can be validated

#### Scenario: accumulated history in a release candidate
- **WHEN** candidate mode evaluates committed HEAD with an older per-release section still present
- **THEN** the candidate is refused until that section is removed, while the single latest record and Release history pointer pass

#### Scenario: examples are not release history
- **WHEN** a legacy-looking heading occurs only inside a fenced code block or HTML comment
- **THEN** it is not treated as a visible accumulated release section

#### Scenario: immutable historical layout
- **WHEN** an existing valid historical tag contains old per-release sections but current HEAD is latest-only
- **THEN** the historical tag remains readable and a clean later candidate can pass without moving or rewriting the tag

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-25 | PARTIAL | `scripts/check-release.py` | `tests/test_release.py` `test_default_rejects_accumulated_release_sections`, `test_candidate_rejects_accumulated_release_sections`, `test_latest_only_layout_and_history_pointer_pass`, `test_fenced_and_commented_legacy_headings_are_ignored` and `test_historical_tag_with_legacy_sections_allows_clean_candidate` (latest-only at every cut) |

### Requirement: The local gate wiring calls the release gate first
<!-- id: alpha-release-discipline-05 -->

The `check-local.sh` wiring SHALL call the gate first after changing to the repository root, forward only an optional `--candidate VERSION`, and leave the cargo checks unchanged.

#### Scenario: local gate wiring
- **WHEN** a developer runs `scripts/check-local.sh` with or without `--candidate VERSION`
- **THEN** the release gate runs first with that optional candidate and the unchanged cargo checks follow

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-release-discipline-05 | PARTIAL | `scripts/check-local.sh` | `tests/test_gate_wiring.py` `test_local_check_runs_the_release_gate_first` (the local gate wiring calls `scripts/check-release.py` before the floors, the slice ledger and the suite) |
