# Tasks: validator-conformance corrections

No task box is ticked by the implementing commits; the post-commit audit owns
ticks. Every evidence line names the validator version that produced it
(pinned `1.14.3`).

## D1 — Closure rows into requirement blocks

- [ ] 1.1 Dissolve every `## Closure` section in `openspec/changes/*/specs/*/spec.md`
  into per-requirement `#### Closure` mini-tables (row shape unchanged), per
  design D1. Evidence needed: the 39 validator warnings gone on pinned 1.14.3
  and `implementation_audit.py` before/after counts unchanged in substance.
- [ ] 1.2 Handle rows whose id is not defined in their own file (the two
  `gate-int-05` renditions) per D1's edge case. Evidence needed: the row is
  still discoverable and named.
- [ ] 1.3 Update `openspec/STATE-VOCABULARY.md`'s closure-table location
  sentence to the new home, with a dated note. Evidence needed: the vocabulary
  file and the deltas agree.

## D2 — Long requirements shed examples

- [ ] 2.1 For each of the 34 over-500-character requirements, move examples and
  edge cases into `#### Scenario:` blocks per D2; SHALL text keeps its force.
  Evidence needed: the 34 warnings gone; a before/after list of the touched
  requirement titles.
- [ ] 2.2 Record every `SPLIT-NEEDED` case (two independent behaviors in one
  requirement) in this file's addendum instead of minting ids. Evidence needed:
  the list exists and names the requirements.

## D3 — Size findings

- [ ] 3.1 `scripts/slice_ledger.py`: add the reasoned size override per D3
  (one-file porting constraint, appendix identity). Evidence needed: the
  `regression` size summary shows the file under its effective limit and the
  override carries its reason.
- [ ] 3.2 `src/local_chat_api.rs`: shed three lines of real debt (preferred) or
  raise the override with a reason. Evidence needed: the size summary shows 0
  over hard limit for this file and `cargo test --all-features` is green.
- [ ] 3.3 `tests/preflight.rs`: split or trim below the limit per D3. Evidence
  needed: the size summary clean and `cargo test --locked` green.

## D4 — Archive-refused deltas

- [ ] 4.1 Disposition the four MODIFIED-without-target deltas per D4 (convert to
  ADDED where the requirement is new in substance, else record the pairing).
  Evidence needed: the four INFO lines resolved or explicitly recorded; no
  requirement text altered.

## D5 — Validation of record

- [ ] 5.1 Re-run `openspec validate --all --strict` on pinned 1.14.3 and record
  `62 passed, 0 failed` with the version string in the evidence. Evidence
  needed: the command output naming 1.14.3.
- [ ] 5.2 Run the full AIGGP suite and record the gate-report lines; only the
  tracked `completion-audit` and `openspec-proof` may FAIL. Evidence needed:
  the suite summary.
- [ ] 5.3 Record `implementation_audit.py --root . --report` before/after and
  confirm the closure move lost no binding. Evidence needed: both counts.
