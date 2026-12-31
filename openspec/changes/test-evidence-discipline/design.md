## Decisions

- **The named tests are resolved in the accepted tree, not in the working
  copy.** The evidence check reads `path` and `path::selector` entries with the
  same `git show <sha>:<path>` helper the gate already uses to prove the note and
  evidence paths exist, so a name that was added after the acceptance cannot
  satisfy it. A file name alone is not enough for a selector entry: the
  selector's leaf text must appear in that file at that commit.
- **The section is named, and the section — not the whole note — is read.** A
  record must carry the literal heading `Tests executed:` (a Markdown heading is
  allowed). The section ends at the next heading or at the first blank line after
  an entry, so a pass count, prose or a conclusion below it is never mistaken for
  a test name, and a note that merely says "tests were run" still names nothing.
- **The boundary is a recorded instant.** `EVIDENCE_RULE_FROM` is the cut point.
  An acceptance whose recorded event time is earlier is grandfathered and is
  never reddened by a rule that did not exist when it was made. A boundary read
  back from history would have to guess which commit "introduced" the rule and
  would rewrite the meaning of past acceptances, which this package refuses to do.
- **Acceptance refuses; the check reports.** `accept` raises before writing the
  event, so a refused acceptance leaves the partition in review and no state is
  half-written. `check` cannot refuse an event that already exists without
  retroactively reddening it, so it prints the same `[claim-ledger]` finding line
  the replayed gate uses and reports FAIL. The `check` wrapper runs the existing
  replay first, so a broken ledger still reports its own reason.
- **No bypass switch and no environment variable.** The rule is not selectable:
  there is no flag, no override and no second code path that skips the check. The
  mutation control test removes the enforcement line from a copy of the gate and
  proves the negative test then passes, so the test measures this refusal and not
  a larger proxy.
- **The rule grants no authority.** Requiring evidence is not permission to
  obtain it. Device, driver, model and runner work stays a separate HOLD; a
  behavior that cannot execute in the default check path is recorded as untested
  with an owner and blocker, never waived and never given a CPU product path so
  it can run in the test phase.
- **The open gaps live in this change.** The repository has no in-tree
  open-findings register: the failure registry holds fixed defects, append-only,
  and `collab block` blocks a claimed partition. So the three gaps are a blocking
  note in this change's `findings.md`, each row naming its label, revision,
  command, owner and resolution criteria.

## Interfaces

- **Evidence record:** a Markdown file reachable as the reviewer note and every
  submitted evidence path at the accepted commit, containing the heading
  `Tests executed:` and at least one entry of the form `tests/x.py`,
  `tests/x.rs` or `path::selector` where `path` ends in `.py` or `.rs`.
- **Refusals:** exit 1 with a message naming the partition, the missing section
  or the absent target and the abbreviated commit. No state is written.
- **Findings:** `[claim-ledger] <PT-nnnn>: <reason> (test-evidence-discipline-04)`
  on stderr, followed by `gate-report: claim-ledger FAIL — N test-evidence
  finding(s)`; the process exits 1.

## Tradeoffs

- A strict entry shape is less convenient than free prose. It is the point: a
  name that cannot be resolved is not evidence, and convenience is how the label
  drifted the first time.
- The instant boundary leaves a short grandfathering window in exchange for never
  rewriting an acceptance. The alternative — a historical commit comparison —
  would quietly exempt or condemn rows depending on merge shape.
- Requiring every entry to resolve refuses a record that cites a test the
  accepted commit renamed. That is the intended reading: the record must name
  what ran at the accepted tree.
