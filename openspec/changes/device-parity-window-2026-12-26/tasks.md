# Tasks

Tick discipline: no row is ticked by this package's change commits. The independent post-commit audit of the landing owns every tick.

## Envelope amendment

- [ ] Modify the `device-qualification` requirement to split qualification/model-workload/unattended runs (full envelope unchanged) from supervised fixture-parity device-lane checks (recorded readiness, stock driver, attended, no model, no performance claim, never P5, never cross-credited); the delta spec carries no new requirement ids. Evidence needed: inspected (`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`).
- [ ] Amend `docs/GPU-PLAN.md`'s hardware-envelope section to state the two classes in one place and cite the owner ruling and this package, so the plan document and the spec cannot disagree. Evidence needed: inspected.
- [ ] State the run-start readiness record in the design (watchdog + node, no model ports, page-cache mitigation, LLM OFF) and carry the two open items (switched-PDU reachability, restart-counter alerts) as named blockers for the first qualification window. Evidence needed: measured (window log, gitignored `infra-info/`).

## Measured window recorded

- [ ] Record the 2026-12-26 stock fixture-gate parity run verbatim (device identity, 14 deltas all 0.0e0, `CUDA parity PASS atol=1e-5 rtol=1e-5`) and the three repeat wall times, labelled measured, cell = 16 GiB Ada product-qualification, lane = proprietary. Evidence needed: measured (`./target/debug/rustilio-engine check-cuda 0`, retained logs).
- [ ] Record the three fixture pipelines (`run cuda bigram/residual/contextual`) with their parity lines and token streams. Evidence needed: measured.
- [ ] Keep the nvdriver lane NOT_RUN in every row of this window, with its blocker named (no pre-provisioned nvdriver cell yet) and no cross-credit. Evidence needed: inspected (`docs/BENCH.md`).

## Bench documentation

- [ ] Create `docs/BENCH.md`: per-cell, per-lane table, lane and cell on every row, command and revision cited, parity scope explicit (fixture-level, not performance), NOT_RUN rows with named blockers. Evidence needed: inspected.
- [ ] Link it from README outside the alpha note block. Evidence needed: inspected (`scripts/check-release.py` note-match stays green).
- [ ] Add the window's repeat-run timings so the document grows per window rather than being written once. Evidence needed: measured.

## Registration (audit-owned)

- [ ] Register the package in `openspec/SPRINTS.md`; add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`; regenerate `openspec/INDEX.md`; run the gate set. Evidence needed: measured.
