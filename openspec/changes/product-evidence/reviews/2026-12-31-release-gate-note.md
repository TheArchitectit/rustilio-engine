# Review — release-gate note window (FAIL-RELEASE-NOTE-AT-TAG)

- **Branch:** `work/2026-12-31-release-gate-note`
- **Verdict: PASS** at `12e32f28fbacbb24183dd31b300b5926a6bb4827`
  (base `feeffac9c92e955169c36775e52de9871deed023` = current `origin/main`, which
  is also the `v0.1.0-alpha.79` tag position)
- Commits: `a53319e` fix + tests + docs + checksums + scope overrides,
  `764ab23` registry row, `11b3cf7` binding re-stamp, `12e32f2` tracking board.
- Reviewer: independent; did not write this code, did not modify the worktree,
  any tag, the ledger or the registry.

## Ruling on point 1 — conformance fix, not a weakening

The change replaces one proxy with the requirement it approximated. The old gate
refused a tag whose README block equalled its first parent's block, which forces
the record commit to *be* the tag commit. The new gate requires the tag's block
to name that tag (`validate_note_section`, unchanged), some commit in
`(previous release position, tag position]` to have written that block
(`window_introduction` / `introduces_note`), the Changed text to differ from
every earlier release's (`prior`, unchanged), and — when the tag commit replaced
an older release's block — to differ from the text it replaced.

Every protection survives, each with an asserted test:

| Protection | Test |
| --- | --- |
| numbering contiguous 1..N, malformed/zero-padded names refused | `test_gap_out_of_order_off_line_and_pre_base_tags`, `test_bad_tag_names_rejected` |
| every tag carries the README block naming it | `test_repeated_cycles_and_note_mismatch` ("no longer matches"), `test_tag_only_release_with_an_inherited_note_is_refused` |
| Changed differs from every earlier release; cosmetic variants refused | `test_cosmetic_variant_counts_as_reuse` |
| stale note (block inherited from before the window) refused, message keeps identifying the stale case | `test_tag_only_release_with_an_inherited_note_is_refused`, `test_merge_brought_tag_with_a_stale_note_is_refused`, `TestReleaseNoteWindow.test_block_written_before_the_window_is_refused` |
| Changed copied from the replaced block of a *different* release refused | `test_changed_copied_from_the_replaced_block_is_refused` |
| the fixed case accepted | `test_note_introduced_before_the_tag_passes`, `ReleaseGateTopologyTests.test_record_introduced_before_the_tag_is_accepted`, `TestReleaseNoteWindow.test_block_written_inside_the_window_is_accepted` |
| out of order / shares a commit / off-line refused | `test_gap_out_of_order_off_line_and_pre_base_tags` (out of order, off-line twice); unchanged code path for the shared-commit arm, probed below |
| `window_counts`, overrun, candidate mode semantics | `test_threshold_refused_in_default_and_candidate_modes`, `test_after_tag_window_limit_fails`, `test_over_limit_candidate_is_refused`, `test_closed_window_over_limit_is_recorded_not_passed`, `test_candidate_audits_prior_releases`, `test_bootstrap_count_and_candidate` |

Old assertions were **updated, not deleted**: the only removed test body is
`test_unchanged_note_and_tag_only_release` (1 body, 2 assertions), which now
lives as `test_note_introduced_before_the_tag_passes` (passes) plus
`test_tag_only_release_with_an_inherited_note_is_refused` (refused). `git diff`
over the two test files shows no other deleted line, and the test-name sets
differ only by additions and that one replacement.

`window_counts`, `overrun`, `recovered`, `finish` and the candidate sequence
rule are untouched by the diff; `candidate_mode` keeps the same meaning (the
same predicate read over `(last release, HEAD]`), so the misplacement cannot
pass in preview either.

Probed in throwaway clones (no tag or branch in the worktree touched):

- record commit, then a review note, then a gate fix, tag at the tip → **PASS**
  (`count=0 limit=5 remaining=5 latest=v0.1.0-alpha.80`).
- same shape in `--candidate v0.1.0-alpha.80` with the record earlier in the
  window → **PASS**.
- a tag whose block was written before the window's start (previous tag brought
  in late by a merge) → **REFUSED**, `the note is unchanged in this window (the
  block was introduced at 01ef925f7025 before this window's start; the note is
  unchanged from its first parent)`.
- a new tag carrying an older release's block → **REFUSED** (`heading is
  '## Latest alpha: v0.1.0-alpha.78', expected '## Latest alpha: v0.1.0-alpha.80'`).
- re-tagging an old commit → **REFUSED** (`out of order or shares a commit with
  a prior tag`); an extra tag on a tagged commit → same refusal.
- Changed text reused verbatim and reused as a pure case/punctuation variant of
  `v0.1.0-alpha.79` → **REFUSED** (`Changed reuses its parent's text`).

## Findings, by severity

No blocking finding.

1. **Low — the scanner reports the registry regression but exits 0.**
   With the removed comparison restored, `regression_check.py --unstaged` prints
   `[U+1F6AB] HIGH - FAIL-RELEASE-NOTE-AT-TAG at scripts/check-release.py:332` with the
   matched pattern and added line, then still ends `gate-report: regression OK`
   with exit 0. This is pre-existing harness behaviour (the same holds for
   `FAIL-RELEASE-MERGED-TAG`), unchanged by this branch; it means the pattern is
   a report-level guard, not an exit-code guard. Owner follow-up, not this
   landing.
2. **Low — quoted line numbers drift.** The `764ab23` message says the probe
   re-added the line at `scripts/check-release.py:334`; in my reversion the
   finding lands at 332. The finding itself reproduces exactly; only the line
   number is text-shape dependent.
3. **Info — doc ordering.** `docs/RELEASING.md` leads with "Put the tag at the
   release-record commit, or make the record the landing's last commit", while
   the gate accepts the record anywhere in the window; the next sentence states
   that rule correctly, so there is no contradiction. The paragraph strengthens
   rather than weakens "do not move, delete or rewrite an existing tag", which is
   unchanged directly above it.
4. **Info — the shared-commit arm has no named unit test.** `previous == commit`
   is unchanged code and is refused in practice (probed twice); only its absence
   from the named list is worth noting.
5. **Info — size overrides raise, not split.** `tests/test_release.py` 698 → 810
   and `tests/test_prevention.py` 749 → 775, both already over the 600 test cap
   before this change, now under reasoned `hard` overrides with a named
   follow-up. Numbers verified against both commits; the debt precedes this
   branch.

## Point 2 — registry row (`764ab23`)

Append-only: the prevention gate reports `rows=9 named_tests=9
registry=AIGGP append_only=clean`, its own history walk over
`ec03e425..HEAD` finds no edited earlier byte, and the row is the only added
line. Shape matches the prior AIGGP row `FAIL-RELEASE-MERGED-TAG` (same 16 keys,
`file_glob`, `updated_at`, `evidence`, `spec_path`, `regression_test`).
`fix_commit` = `a53319e50e30588fc5acf74b99de5cc8d4e6e7c6`, an ancestor of HEAD.
`regression_test` = `ReleaseGateTopologyTests.test_record_introduced_before_the_tag_is_accepted`,
which exists and, with the old comparison restored, fails with
`release v0.1.0-alpha.1 README: the note is unchanged from its first parent`.
`regression_pattern` `pnote\.block_text\s*==\s*note\.block_text` fires on the
reversion (probe above). `spec_path` `docs/RELEASING.md` exists;
`affected_files` paths all exist.

## Point 3 — the two data commits

- `11b3cf7`: 82 rows before and after, identical order, five rows changed, and in
  each row the only differing field is `spec_sha256` (`c84491d3…` → `6345d875…`)
  on the five residency-policy-bound requirements (13–17 / PT-0031, 0045, 0046,
  0047, 0048). `sha256sum` of the residency-policy spec at `0e20430` equals
  `6345d875068df95dfd15bc9ebfe827b291da24a18940974dc680fc9f48c187d0`, matching
  the new value and the current file; `scripts/partition-scopes.py` reports no
  drift. No renumbering, no drops.
- `12e32f2`: only `openspec/slices/tracking.md`; the three status cells
  SL-0045/0046/0047 proposed → accepted and the parent-ready list they feed.
  `scripts/slices-tracker.py` regenerates the file byte-identically at this tip.
- Provenance in the messages is true: ledger accept times are PT-0048
  19:20:00Z, PT-0047 19:44:54Z, PT-0046 20:15:36Z, which fall in the windows of
  `4ff41ba` (19:06:10Z), `7590d56` (19:41:30Z) and `feeffac` (20:09:49Z)
  respectively, so "accepted under 4ff41ba / 7590d56 / feeffac" holds. The row
  timestamps in the registry and checksums are consistent with the commit times.

## Point 5 — gates re-run at `12e32f2` (inspected, unwrapped)

```
cargo fmt --all -- --check                                  PASS
cargo test --locked                                         PASS
cargo test --locked --all-features                          PASS
cargo clippy --locked --all-targets --all-features -D warn   clean
python3 -B tests/test_prevention.py                         rows=9 named_tests=9 append_only=clean
python3 -B tests/test_release.py                            Ran 45 tests OK
python3 -B tests/test_slices_tracker.py                     Ran 12 tests OK
python3 -B .devgate/scripts/gen-checksums.py verify --repo .  124 checksums match
python3 -B scripts/check-release.py                         PASS count=4 limit=5 remaining=1 latest=v0.1.0-alpha.79
```

Labels: these are **inspected** runs under the lead's explicit command list with
`CARGO_TARGET_DIR` and `TMPDIR` outside the checkout; they are not the wrapped
`scripts/rebuild.py` rebuild, so they carry no live nvdriver or Rust identity
claim. The nvdriver source gate does not apply: this branch touches no nvdriver
or alternate-driver surface. No device, GPU, network or CI action was taken.
