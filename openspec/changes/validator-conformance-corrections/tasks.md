# Tasks: validator-conformance corrections

No task box is ticked by the implementing commits; the post-commit audit owns
ticks. Every evidence line names the validator version that produced it
(pinned `1.14.3`).

## D1 — Closure rows into requirement blocks

- [x] 1.1 Dissolve every `## Closure` section in `openspec/changes/*/specs/*/spec.md`
  into per-requirement `#### Closure` mini-tables (row shape unchanged), per
  design D1. Evidence needed: the 39 validator warnings gone on pinned 1.14.3
  and `implementation_audit.py` before/after counts unchanged in substance.
- [x] 1.2 Handle rows whose id is not defined in their own file (the two
  `gate-int-05` renditions) per D1's edge case. Evidence needed: the row is
  still discoverable and named.
- [x] 1.3 Update `openspec/STATE-VOCABULARY.md`'s closure-table location
  sentence to the new home, with a dated note. Evidence needed: the vocabulary
  file and the deltas agree.

## D2 — Long requirements shed examples

- [x] 2.1 For each of the 34 over-500-character requirements, move examples and
  edge cases into `#### Scenario:` blocks per D2; SHALL text keeps its force.
  Evidence needed: the 34 warnings gone; a before/after list of the touched
  requirement titles.
- [x] 2.2 Record every `SPLIT-NEEDED` case (two independent behaviors in one
  requirement) in this file's addendum instead of minting ids. Evidence needed:
  the list exists and names the requirements.

## D3 — Size findings

- [x] 3.1 `scripts/slice_ledger.py`: add the reasoned size override per D3
  (one-file porting constraint, appendix identity). Evidence needed: the
  `regression` size summary shows the file under its effective limit and the
  override carries its reason.
- [x] 3.2 `src/local_chat_api.rs`: shed three lines of real debt (preferred) or
  raise the override with a reason. Evidence needed: the size summary shows 0
  over hard limit for this file and `cargo test --all-features` is green.
- [x] 3.3 `tests/preflight.rs`: split or trim below the limit per D3. Evidence
  needed: the size summary clean and `cargo test --locked` green.

## D4 — Archive-refused deltas

- [x] 4.1 Disposition the five MODIFIED-without-target deltas per D4 (convert to
  ADDED where the requirement is new in substance, else record the pairing).
  Evidence needed: the four INFO lines resolved or explicitly recorded; no
  requirement text altered.

## D5 — Validation of record

- [x] 5.1 Re-run `openspec validate --all --strict` on pinned 1.14.3 and record
  `62 passed, 0 failed` with the version string in the evidence. Evidence
  needed: the command output naming 1.14.3.
- [x] 5.2 Run the full AIGGP suite and record the gate-report lines; only the
  tracked `completion-audit` and `openspec-proof` may FAIL. Evidence needed:
  the suite summary.
- [x] 5.3 Record `implementation_audit.py --root . --report` before/after and
  confirm the closure move lost no binding. Evidence needed: both counts.

## Audit pass (2026-12-27)

Independent post-commit audit at `85ad410` (branch `work/audit-2026-12-27`),
pinned validator `1.14.3`. Every box above is ticked on re-run evidence:

- 1.1: at `f86e95c^` the pinned validator reports 39 `## Closure` warnings; at
  HEAD, 0, and `openspec validate --all --strict` is 63 passed / 0 failed. The
  100 closure rows are byte-identical before/after `f86e95c` (0 removed, 0
  added) and after `29965fc`.
- 1.2: the `gate-int-05` row is discoverable at
  `openspec/changes/orev-ruling-bindings/specs/gate-integrity/spec.md:17` and
  named in that package's design and traceability.
- 1.3: `openspec/STATE-VOCABULARY.md` names the `#### Closure` home with the
  2026-12-27 D1 note.
- 2.1: 34 long-requirement warnings at `f86e95c^`; 0 at HEAD. The addendum
  lists all 34 touched titles with before/after body lengths.
- 2.2: the addendum's `## SPLIT-NEEDED` section names 22 requirements; its
  split-resolution table mints 35 ids under O-REV-7.
- 3.1: `scripts/slice_ledger.py` is 521 lines under the reasoned 525 override
  recorded in `.guardrails/scope.json`.
- 3.2: `src/local_chat_api.rs` is 1148 lines under its 1150 override; `cargo
  test --locked --all-features` is 192 passed, 0 failed, 108 ignored.
- 3.3: `tests/preflight.rs` is 292 lines; the `19eadcc` split preserved all 15
  test names identically across `tests/preflight.rs` and
  `tests/preflight_error_boundary.rs`; `cargo test --locked` is 61 passed, 0
  failed.
- 4.1: the pinned validator's five archive-refused INFO lines
  (`device-qualification`, `nvrtc-generation-selection`, `alpha-releases`,
  `gate-int-05`, `chat-api-02`) are recorded as pairings in three
  `traceability.md` files; no requirement text changed. The task text says
  "four"; the actual INFO class is five (commit `365b4b0` records all five) —
  recorded as finding F3 in `docs/review-2026/audit/landing-2026-12-27.md`.
- 5.1: `openspec validate --all --strict` on 1.14.3 -> 63 passed, 0 failed
  (the task text says 62; this package is the 63rd validated item).
- 5.2: the AIGGP suite is 28 OK, 2 FAIL, 2 NOT_RUN — the FAILs are only
  `completion-audit` and `openspec-proof` (tracked), once the gate's documented
  `typescript@5` tool is present; without it `semantic-scan` adds a tooling FAIL
  (finding F5).
- 5.3: `implementation_audit.py --report` gives 100 requirements / 197
  scenarios / 399 named tests both before and after `f86e95c` (the closure move
  lost no binding); at HEAD it is 135 / 249 / 390 (the +35 id split, offset in
  test count by the doubles-rework consolidation). Run with `pytest` present the
  report has 0 `NOT_RUN` verifications; an earlier run on the same head without
  `pytest` read 263 named tests and 7 `NOT_RUN` (the Python-bound verifications),
  which is an environment difference, not a tree change (finding F10).

No acceptance claim was sealed; the gap manifest still carries 20 genuine
absences.

## P0.3c — requirement statements inside the pinned validator limit (rows TK-0132..TK-0134)

- [ ] 2.3 [product-loopback] Split product-loopback-08 by moving scope and refusal details into its existing scenarios; preserve its id and behavior.
- [ ] 2.4 [qwen36-local-chat-api] Split qwen36-local-chat-api-02 by moving both dated corrections into its scenarios; preserve its id and behavior.
- [ ] 2.5 [validator-conformance-corrections] Record the pinned openspec 1.14.3 validate result at the landed head and the two requirement rows cleared.


## Sprint plan — follow-up correction slice

| Sprint | Work | Exit |
| --- | --- | --- |
| 1 | Tasks 2.3–2.5 | Package-aligned corrections preserve the target ids and behavior; strict OpenSpec validation passes; citation-policy tests pass; independent review confirms the partition metadata matches the package and target list. |
