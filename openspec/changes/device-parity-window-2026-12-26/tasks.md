# Tasks

Tick discipline: no row is ticked by this package's change commits. The independent post-commit audit of the landing owns every tick.

## Envelope amendment

- [x] Modify the `device-qualification` requirement to state the three run classes (qualification; supervised fixture parity; supervised driver bring-up, the only class that may change the driver) and split qualification/model-workload/unattended runs (full envelope unchanged) from the two supervised classes (supervised fixture-parity device-lane checks: recorded readiness, stock driver, attended, no model, no performance claim, never P5, never cross-credited); the delta spec carries no new requirement ids. Evidence needed: inspected (`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`).
- [x] Amend `docs/GPU-PLAN.md`'s hardware-envelope section to state the run classes in one place and cite the owner ruling and this package, so the plan document and the spec cannot disagree (three classes: qualification, supervised fixture parity, supervised driver bring-up). Evidence needed: inspected.
- [x] State the run-start readiness record in the design (watchdog + node, no model ports, page-cache mitigation, LLM OFF) and carry the two open items (switched-PDU reachability, restart-counter alerts) as named blockers for the first qualification window. Evidence needed: measured (window log, gitignored `infra-info/`).

## Measured window recorded

- [x] Record the 2026-12-26 stock fixture-gate parity run verbatim (device identity, 14 deltas all 0.0e0, `CUDA parity PASS atol=1e-5 rtol=1e-5`) and the three repeat wall times, labelled measured, cell = 16 GiB Ada product-qualification, lane = proprietary. Evidence needed: measured (`./target/debug/rustilio-engine check-cuda 0`, retained logs).
- [x] Record the prepared-logit fixtures (bigram/residual/contextual) from `check-cuda 0`'s own fixture loop with their parity lines and token streams (`run cuda <model>` prints only backend/model/tokens/stop and is not cited for parity). Evidence needed: measured.
- [x] Keep the nvdriver lane NOT_RUN in every row of this window, with its blocker named (no pre-provisioned nvdriver cell yet) and no cross-credit. Evidence needed: inspected (`docs/BENCH.md`).
- [x] Record the NVRTC compile-success rows (real toolkit, both tests, pass/fail matrix per fixture library) and the `drv-sel-04` CUDA-runtime NOT_RUN identity row. Evidence needed: measured (retained test runs; gitignored window record).

## Bench documentation

- [x] Create `docs/BENCH.md`: per-cell, per-lane table, lane and cell on every row, command and revision cited, parity scope explicit (fixture-level, not performance), NOT_RUN rows with named blockers. Evidence needed: inspected.
- [x] Link it from README outside the alpha note block. Evidence needed: inspected (`scripts/check-release.py` note-match stays green).
- [x] Add the window's repeat-run timings so the document grows per window rather than being written once. Evidence needed: measured.

## Registration (audit-owned)

- [x] Register the package in `openspec/SPRINTS.md`; add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`; regenerate `openspec/INDEX.md`; run the gate set. Evidence needed: measured.

## Follow-ups (not this package)

- [ ] nvdriver cell provisioning window — the named resume goal before any public opening; its own package and pre-provisioned cell.

## Audit record — 2026-12-26 (post-commit audit of 91d26f4 + post-release audit of alpha.10)

Ran automatically after the landing push: 4 finder dimensions, 2 refuters per finding, 37 agents, 14 findings raised, 2 refuted, 12 confirmed; the tick pass adjudicated all ten rows above. Corrections landed in the following commit:

- Restored the demoted `## v0.1.0-alpha.9` README body byte-for-byte from tag `eede05f` (the alpha.9 post-release audit had rewritten a tagged block in place; corrections stay in the audit record, never in the tag text).
- Delta spec: qualification class redefined as every device run other than a supervised check (closes the attended model-workload hole); the install/load/unload/reset prohibition now binds both classes; readiness list carries LLM stack off; identity list names only fields the engine reads, with unread fields (CUDA runtime) NOT_RUN, never defaulted. GPU-PLAN mirrors the same wording.
- Evidence attribution: the prepared-logit parity rows belong to `check-cuda 0`'s fixture loop, not `run cuda` (which prints only backend/model/tokens/stop); BENCH.md, proposal, design and traceability corrected.
- D-REV-1: exact board model and VRAM removed from tracked text (cell label only); raw identity stays in the gitignored window record.
- BENCH identity table: build-tree revision `cb2b673` with the no-compiled-source-change equivalence proof; uncited clock sentence replaced by a cited idle reading; "first recorded device window" qualified against the tracked 2026-12-24 out-of-envelope history record.
- SHA-PROVENANCE new-this-wave row names its cut base `3b52a0066da5b6c45f198852ec7055612ab8e2b0`; the paragraph no longer promises a `pinned` state the package cannot reach yet.

## Correction verification — 2026-12-26 (independent check of the correction commit)

Ran automatically after the correction push: 13 checks, 2 refuters each, 26 agents, 892 tool calls. Eleven checks were refuted by neither reviewer; one (`provenance-row`) was refuted by one of two; one (`run-cuda-attribution-bench`) was refuted by both. Both refuted outcomes are adjudicated in the commits that followed:

- `run-cuda-attribution-bench` (refuted by both): `run cuda <model>` prints four fields — `backend=… model=… tokens=… stop=…` (`src/main.rs:21-27`) — so BENCH.md and the prepared-logit task row now state that exact field list; the earlier abbreviations (`backend/tokens/stop`, `token/stop`) are gone and the three package files agree. The stock-lane driver version 580.196.07 is cited to `nvidia-smi` (re-measured: `580.196.07`), not to `check-cuda`, which prints only the driver kind (`driver=proprietary (proc_version)`, no version).
- `provenance-row` (refuted by one): the `openspec/SHA-PROVENANCE.md` row's cited-evidence cell read `none` while this package cites the full cut-base SHA `3b52a0066da5b6c45f198852ec7055612ab8e2b0`; the row now lists that citation and is recomputed `pinned`.

## Audit record — 2026-12-26 (post-commit audit of 06ec583 + 380e1d2)

Ran automatically after the landing push: 4 finder dimensions, 2 independent refuters per finding, 10 findings raised, 1 refuted, 9 confirmed. The tick pass adjudicated all eleven evidence rows above (including the NVRTC record row), and this record's commit carries that tick. The nine confirmed findings and their corrections, all landed here:

- Driver-version provenance was corrected only in `docs/BENCH.md`; `design.md`, `proposal.md` and `traceability.md` now cite `nvidia-smi` for 580.196.07 and `check-cuda` for the kind only (the D-REV-1 scrub had dropped the old nvidia-smi attributions as collateral).
- `openspec/SHA-PROVENANCE.md`'s row cited evidence `none` while the package carries the full cut-base SHA; the row now lists `3b52a0066da5b6c45f198852ec7055612ab8e2b0` and resolves `new-this-wave` → `pinned`.
- The correction-verification record's per-check tally is corrected (eleven clean, one single-refuted `provenance-row`, one double-refuted `run-cuda-attribution-bench`).
- The all-OpenSpec review record: the qwen36 cluster is 14 packages, not 7; the proof-gate capability counts state both numbers (62 rows over 67 capabilities, 13 carrying ids); "no model-parity row exists anywhere" is reworded to "no executed result, NOT_RUN placeholders in BENCH.md".
- `docs/review-2026/README.md`'s "Rust builds on hold" toolchain line is corrected with a dated note (builds resumed 2026-12-26; A16/stock supervised window recorded).
- `docs/review-2026/external-audit-adjudication-2026-12-26.md` carries a dated correction on the gitleaks allowlist scope (`condition = "AND"`).

One finding was refuted during verification and not acted on. No requirement changed; no tagged block was touched.

## Post-release audit — 2026-12-26 (v0.1.0-alpha.11, d9f7120)

Ran automatically after the release push: 4 finder dimensions, 2 independent refuters per finding, 9 findings raised, 2 refuted, 7 confirmed (two duplicate pairs, five distinct corrections):

- **Release-note tally.** The tagged alpha.11 note says "the correction verification upheld twelve of thirteen checks"; the tracked record corrected in `c85fd78` — the note's own parent — says eleven clean, one refuted by one of two (`provenance-row`) and one by both (`run-cuda-attribution-bench`). A tagged release block is never rewritten, so the discrepancy is recorded here and the next release note carries the corrected tally. This also settles the earlier record's "twelve of thirteen" in `06ec583`'s message.
- **Window gate verdict.** `regression_check --all --no-audit` is NOT_RUN at a tagged HEAD by design (the `--all` range is empty; rc=3, same as the alpha.8/alpha.9 post-release audits). The window verdict is the explicit range: `--range 3b52a00..d9f7120` = OK, 15 checked.
- **D-REV-1, bench fingerprints.** `docs/BENCH.md`'s exact idle telemetry (power limit, maximum SM clock, draw, temperature) is a board fingerprint; it moved to the gitignored window record and tracked text keeps the cell class plus the pointer.
- **D-REV-1, history disclosure.** The exact board model and VRAM total were introduced at `91d26f4` and are therefore part of that commit and the tagged alpha.11 history; the scrub at `2a6155a` covers every later commit. History is not rewritten, so the cell's board identity must be treated as disclosed, with the gitignored window record as the only raw source going forward.
- **Tick count.** The earlier audit record's "all ten" is corrected to all eleven evidence rows.

Two findings were refuted during verification and not acted on (the A16 / 16 GiB cell labels are not a leak, and the rustfmt/pytest-absence claim holds). The nvdriver provisioning row stays unticked — no such package exists yet. No requirement changed; no tagged block rewritten.
