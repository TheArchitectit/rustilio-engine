## Why

Nothing in this repository forbade calling a behavior done because a human meant
to test it later. A record could describe a feature as deliberately untested, a
footnote could stand in for a measurement, and a partition could be accepted on
prose. Every such label is a claim with no executed evidence behind it, and a
reviewer had no machine-checkable way to tell an executed test from an intention.

This change states the tested-before-done rule and puts it in the acceptance
gate. Evidence has two mandatory legs: the check path and the GPU. A new
acceptance must name tests that ran at the accepted commit on both, those names
must resolve in that tree, and the claim-ledger check reports an accepted
partition missing a leg. A partition with one leg is unaccepted, never accepted
with a pending note.

The rule covers supervised GPU test execution and architect-directed device
work. It forbids claiming untested behavior: a driver install, module load, reset,
reboot, power cycle or qualification run is in scope as self-authorized work: the AI sets up its own safeguards and executes, and a behavior that needs one and has no
such direction is recorded as untested with a named owner rather than exempted.

## What Changes

- Add the `test-evidence` capability delta: both legs named and executed at that
  commit; unexecuted behavior unclaimable and tracked as an owned finding;
  supervised GPU tests authorized and nothing more; acceptance fails closed.
- Enforce it in `scripts/slice_partitions.py`: `accept` refuses unless a record
  in the acceptance set carries `Tests executed:` and `GPU tests executed:`
  sections. A check-path entry is a test file or `path::selector` present at the
  accepted commit. A GPU entry is exactly one of two forms bound to that commit:
  a row of `scripts/run-gpu-tests.sh` (or `scripts/run-gpu-workload.sh`) that the
  runner's text emits at that SHA, or a recorded battery result carrying the SHA;
  an ordinary test file under the GPU heading is refused by name. `check` prints
  a `[claim-ledger]` finding and reports FAIL for an accepted partition missing a
  leg.
- Bind the rule forward only. Acceptances recorded before the rule landed are
  grandfathered by a recorded instant, so no accepted partition is reddened
  retroactively; there is no skip, waive or bypass switch.
- Register three known gaps as open findings with owners and resolution criteria
  in this change's `findings.md`: the unproven served-row join key (F1, owner
  branch named), the single-merge release-arrival collapse in
  `scripts/check-release.py` (F2, owner branch named) and the two test suites
  above the size cap (F3). None is fixed here.
- Add a "Tested before done" section to `CONTRIBUTING.md` and a short bullet
  under CLAUDE.md's "Evidence and documentation".

## Impact

The five requirement ids are not bound to a partition row: this change claims no
partition, the ids are carried by this change's own traceability table, and no
gate requires a binding (the slices tooling renders 48 partitions either way).

Local tooling, tests and documentation only: `scripts/slice_partitions.py`,
`tests/test_slice_ledger.py`, two fixture notes that accept partitions,
`CONTRIBUTING.md`, `CLAUDE.md`, a pointer line in `docs/HANDOFF.md`,
`CHECKSUMS.sha256` and this change's files. No `src/`, release-gate, model,
driver or workflow change. The evidence parser adds no dependency; it reads the
accepted commit's own tree through the existing Git helper. No GPU run is made by
this package.
