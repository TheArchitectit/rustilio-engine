## Decisions

- **The named tests are resolved in the accepted tree, not in the working
  copy.** The evidence check reads `path` and `path::selector` entries with the
  same `git show <sha>:<path>` helper the gate already uses to prove the note and
  evidence paths exist, so a name that was added after the acceptance cannot
  satisfy it. A file name alone is not enough for a selector entry: the
  selector's leaf text must appear in that file at that commit.
- **Two legs, both mandatory.** The check-path leg names test files or selectors.
  The GPU leg has exactly two forms and both are bound to the accepted commit: a
  row of `scripts/run-gpu-tests.sh` (or `scripts/run-gpu-workload.sh`) that the
  runner's own text emits at that SHA, or a recorded battery result that carries
  the SHA. An ordinary test file is neither, whatever its name, and is refused by
  name; a result for a different commit is refused. Neither leg substitutes for
  the other, and there is no "accepted with GPU pending" state: the gate refuses
  before writing the event.
- **The GPU leg is evidence for one SHA and nothing wider.** A recorded result
  whose text carries a different commit is refused. A passing GPU test at a
  commit supports that test at that commit; it does not assert a qualification,
  a supported device or a P5 row, and it changes no hardware state.
- **The section is named, and the section — not the whole note — is read.** A
  record must carry the literal headings `Tests executed:` and
  `GPU tests executed:`, in the Markdown or the plain-text spelling. A section
  ends at the next heading (either spelling, blank line or not) or at the first
  blank line after an entry, so a pass count, prose or a conclusion below it is
  never mistaken for a test name.
- **The boundary is the landing instant, read from the acceptance event.**
  `EVIDENCE_RULE_FROM` holds the instant this rule landed. An acceptance whose
  own event stamp is earlier is grandfathered and is never reddened by a rule
  that did not exist when it was made; the comparison reads the acceptance event,
  not the partition's last event, so a later heartbeat, release or reopen cannot
  redden an acceptance after the fact. A boundary read back from history would
  have to guess which commit introduced the rule and would rewrite the meaning of
  past acceptances, which this package refuses.
- **Acceptance refuses; the check reports.** `accept` raises before writing the
  event, so a refused acceptance leaves the partition in review. `check` cannot
  refuse an event that already exists without retroactively reddening it, so it
  prints the same `[claim-ledger]` finding line the replayed gate uses and
  reports FAIL, after the replay has reported its own reason.
- **No bypass switch and no environment variable.** There is no flag, override or
  second code path that skips a leg. Two mutation controls each remove one
  enforcement line from a copy of the gate and prove the matching negative test
  then passes, so each refusal test measures its own check.
- **The open gaps live in this change.** The repository has no in-tree
  open-findings register: the failure registry holds fixed defects, append-only,
  and `collab block` blocks a claimed partition. So the three gaps are a blocking
  note in this change's `findings.md`, each row naming its label, revision,
  command, owner and resolution criteria.

## Interfaces

- **Evidence record:** a Markdown file reachable as the reviewer note and every
  submitted evidence path at the accepted commit, containing the headings
  `Tests executed:` and `GPU tests executed:`, each with at least one entry.
- **Check-path entry:** `tests/x.py`, `tests/x.rs` or `path::selector` where
  `path` ends in `.py` or `.rs`.
- **GPU entry:** a row of a tracked GPU runner (`scripts/run-gpu-tests.sh` or
  `scripts/run-gpu-workload.sh` with `::row-name`, where the name matches the
  runner's own row shape and the runner has a `row <name>` or `fail <name>` line
  for it at the accepted commit; a name built from a loop variable is accepted
  only when the leaf appears in the `for <var> in …` list the runner iterates at
  that commit, and a family whose list cannot be parsed is refused) or a
  recorded result (`path` ending `.md`,
  `.json` or `.txt`) that names the battery it reports and carries full 40-hex
  SHAs, each an ancestor of (or equal to) the accepted commit. Any other
  path, including a test file, is refused as not GPU evidence.
- **Refusals:** exit 1 with a message naming the partition, the missing section
  or the absent target and the abbreviated commit. No state is written.
- **Findings:** `[claim-ledger] <PT-nnnn>: <reason> (test-evidence-discipline-04|05)`
  on stderr, followed by `gate-report: claim-ledger FAIL — N test-evidence
  finding(s)`; the process exits 1.

## Tradeoffs

- A strict entry shape is less convenient than free prose. It is the point: a
  name that cannot be resolved is not evidence.
- The GPU leg makes every acceptance depend on a run that agents may not start on
  their own. The standing battery result at the accepted commit is the intended
  route for tooling-only changes, a runner row binds the leg to the battery that
  emits it, and a change with a GPU surface waits for a supervised run instead of
  being exempted.
- The instant boundary leaves a short grandfathering window in exchange for never
  rewriting an acceptance.
- Requiring every entry to resolve refuses a record that cites a target the
  accepted commit renamed. That is the intended reading: the record must name
  what ran at the accepted tree.
