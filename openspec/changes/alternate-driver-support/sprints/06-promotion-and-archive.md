# Sprint 06 — promotion and archive

**Goal:** make the blocking decision and close the change honestly.
**Owner:** lead + named owners (D-5, D-6).
**Depends on:** Sprint 05 (3/3 green) and D-5.
**State:** BLOCKED.
**Branch scope:** `.github/workflows/cuda-nvdriver.yml`,
`openspec/gate-config.json` and `.guardrails/spec-dispositions.json` are present
on this branch. `.github/workflows/specs.yml` and `.devgate/` are not; they live
on the CI-wiring branch (see step 2).

## Steps

1. Record D-5: promote the lane to blocking, or keep it advisory. Name the green
   run that justifies promotion and the owner who accepted it.

2. If promoted:
   - add the nightly schedule to `.github/workflows/cuda-nvdriver.yml` (present
     here);
   - make the workflow a required check for `main` only (not PRs, where a GPU
     outage would block unrelated work);
   - change `openspec/gate-config.json` (present here) to
     `{"default_mode":"advisory","specs":{"nvdriver-ci-lane":"blocking"}}`;
   - change the traceability step in `.github/workflows/specs.yml` to fail on
     a non-zero traceability exit and to run `--require-dispositions` as a hard
     gate. Without both, "blocking" is a label with no consequence. **That file
     and `.devgate/` exist only on the CI-wiring branch**, so do this bullet
     there after the branch lands (or create the file there); it cannot run on a
     clean clone of `main`.

3. Update every support claim to name the tested cell (driver version, device,
   model path). Remove or re-label any `BEHAVIOR-PENDING` row that is now
   measured.

4. Update `.guardrails/spec-dispositions.json`: `drv-lane-01`, `-03` and `-05`
   must either become marker-covered (with a named test/artifact) or be
   re-dispositioned with the new evidence. `--require-dispositions` must report
   0 pending rows.

5. Archive ceremony, only after 1–4:
   - mark every task in `tasks.md` complete with its evidence;
   - `openspec archive alternate-driver-support -y` (add `--skip-specs` only
     if the owner decides not to publish `openspec/specs/` in this repository;
     record that decision, because it means the capability has no main spec);
   - `openspec validate --all --strict`;
   - `python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions`
     (the `.devgate/` script comes with the CI-wiring branch; run this there);
   - update `CHANGELOG.md` if the repository adopts one; re-base path-pinned
     records if the archive move changes paths.

6. Record the decision in the sprint dispatch guide and close the sprint.

## Acceptance

- A written D-5 decision with an owner and a run id.
- If promoted, the workflow and gate config both enforce; a deliberately
  uncovered requirement fails the job (prove it once, then revert the probe).
- `--require-dispositions` reports 0 pending lane rows.
- The archive move leaves strict validation and traceability green.

## Stop conditions

- Fewer than 3 green runs, or any unmeasured cell: do not archive; keep the
  change active.
- A promotion that only changes the config but not the workflow: reject; it is a
  no-op label.
