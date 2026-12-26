# Tasks

Tick discipline: no row is ticked by this package's change commits. The independent post-commit audit of the landing owns every tick.

## Envelope amendment

- [x] Modify the `device-qualification` requirement to split qualification/model-workload/unattended runs (full envelope unchanged) from supervised fixture-parity device-lane checks (recorded readiness, stock driver, attended, no model, no performance claim, never P5, never cross-credited); the delta spec carries no new requirement ids. Evidence needed: inspected (`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`).
- [x] Amend `docs/GPU-PLAN.md`'s hardware-envelope section to state the two classes in one place and cite the owner ruling and this package, so the plan document and the spec cannot disagree. Evidence needed: inspected.
- [x] State the run-start readiness record in the design (watchdog + node, no model ports, page-cache mitigation, LLM OFF) and carry the two open items (switched-PDU reachability, restart-counter alerts) as named blockers for the first qualification window. Evidence needed: measured (window log, gitignored `infra-info/`).

## Measured window recorded

- [x] Record the 2026-12-26 stock fixture-gate parity run verbatim (device identity, 14 deltas all 0.0e0, `CUDA parity PASS atol=1e-5 rtol=1e-5`) and the three repeat wall times, labelled measured, cell = 16 GiB Ada product-qualification, lane = proprietary. Evidence needed: measured (`./target/debug/rustilio-engine check-cuda 0`, retained logs).
- [x] Record the prepared-logit fixtures (bigram/residual/contextual) from `check-cuda 0`'s own fixture loop with their parity lines and token streams (`run cuda <model>` prints only backend/model/tokens/stop and is not cited for parity). Evidence needed: measured.
- [x] Keep the nvdriver lane NOT_RUN in every row of this window, with its blocker named (no pre-provisioned nvdriver cell yet) and no cross-credit. Evidence needed: inspected (`docs/BENCH.md`).
- [ ] Record the NVRTC compile-success rows (real toolkit, both tests, pass/fail matrix per fixture library) and the `drv-sel-04` CUDA-runtime NOT_RUN identity row. Evidence needed: measured (retained test runs; gitignored window record).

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

Ran automatically after the correction push: 13 checks, 2 refuters each, 26 agents, 892 tool calls. Twelve checks refuted by neither reviewer. One check (`run-cuda-attribution-bench`) was refuted by both reviewers on the accuracy of the replacement sentence, and its correction landed in the following commit:

- `run cuda <model>` prints four fields — `backend=… model=… tokens=… stop=…` (`src/main.rs:21-27`) — so BENCH.md and the prepared-logit task row now state that exact field list; the earlier abbreviations (`backend/tokens/stop`, `token/stop`) are gone and the three package files agree.
- The stock-lane driver version 580.196.07 is cited to `nvidia-smi` (re-measured: `580.196.07`), not to `check-cuda`, which prints only the driver kind (`driver=proprietary (proc_version)`, no version).
