## Why

Nothing in this repository forbade calling a behavior done because a human meant
to test it later. A record could describe a feature as deliberately untested, a
footnote could stand in for a measurement, and a partition could be accepted on
prose. Every such label is a claim with no executed evidence behind it, and a
reviewer had no machine-checkable way to tell an executed test from an intention.

This change states the tested-before-done rule and puts it in the acceptance
gate: a new acceptance must name the tests that ran at the accepted commit and
those names must resolve in that tree, and the claim-ledger check reports an
accepted partition whose record names none. It also states, in the same place,
that the rule forbids claiming untested behavior and grants no authority to
obtain the evidence: a device, driver, model or runner action needs its own
approval, so a behavior that cannot execute in the default check path stays
unclaimed with a named owner instead of being exempted.

## What Changes

- Add the `test-evidence` capability delta: no claim, acceptance or release of a
  behavior without named tests executed at that commit; unexecuted behavior is
  unclaimable and tracked as an owned finding; the rule authorizes no device,
  driver or model action; the gate refuses and reports, failing closed.
- Enforce it in `scripts/slice_partitions.py`: `accept` refuses unless a record
  in the acceptance set carries a `Tests executed:` section whose entries are
  test files or `path::selector` names present at the accepted commit; `check`
  prints a `[claim-ledger]` finding and reports FAIL for an accepted partition
  that names none.
- Bind the rule forward only. Acceptances recorded before the rule landed are
  grandfathered by a recorded instant, so no accepted partition is reddened
  retroactively; there is no skip, waive or bypass switch.
- Register three known gaps as open findings with owners and resolution criteria
  in this change's `findings.md`: the unproven served-row join key (F1), the
  single-merge release-arrival collapse in `scripts/check-release.py` (F2) and
  the two test suites above the size cap (F3). None is fixed here.
- Add a "Tested before done" section to `CONTRIBUTING.md` and a short bullet
  under CLAUDE.md's "Evidence and documentation".

## Impact

Local tooling, tests and documentation only: `scripts/slice_partitions.py`,
`tests/test_slice_ledger.py`, `CONTRIBUTING.md`, `CLAUDE.md`, a pointer line in
`docs/HANDOFF.md`, `CHECKSUMS.sha256` and this change's files. No `src/`,
release-gate, model, device, driver or workflow action. The evidence parser adds
no dependency; it reads the accepted commit's own tree through the existing Git
helper.
