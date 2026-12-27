# Core docs audit — core, reference, operator queue, SDK
Pin: `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (`research/alternate-driver-support`), read-only via `git show HEAD`. 32 core paths reviewed. `HEAD` throughout means that pinned revision, not any later revision. No network/hardware/tests/builds used; only on-disk text inspected.

## Summary
The core corpus is conservative and evidence-labelled: it consistently separates offline compilation from device execution, separates package presence from support, and avoids parity claims. That discipline is the strongest part. The actionable problems are structural, not rhetorical:
1. The three core OpenSpec packages have no requirement IDs, so traceability is prose and the advertised traceability gate cannot bind.
2. `openspec/gate-config.json` is empty/advisory, so "strict 40/40" and "0 unhandled" gate language is unenforced.
3. `openspec/SPRINTS.md` lists only one active change, but two more core packages still have open tasks and no `sprint-plan.md`.
4. Several current docs disagree on test counts and one says no CI workflow exists while a workflow file is present.
5. `docs/DIGEST-FOLLOWUPS.md` is entirely unrelated-project backlog contamination.

## Ranked gaps (most severe first)

### G1 (HIGH) — No requirement IDs in any core OpenSpec package
All three core specs use bare `### Requirement:` headings with no stable ID/marker:
- `openspec/changes/session-resident-activations/specs/resident-fp32-pipeline/spec.md:3,10,23`
- `openspec/changes/smollm2-cpu/specs/smollm2-cpu/spec.md:3,14`
- `openspec/changes/strata-parity-baseline/specs/parity-evidence/spec.md:3,14`
By contrast the driver lane uses `<!-- id: drv-lane-01 -->` etc. (`openspec/changes/alternate-driver-support/specs/nvdriver-ci-lane/spec.md:4`). Consequence: the package `traceability.md` tables map prose→tests, not requirement→evidence, so `spec_traceability.py --require-dispositions` (required by `openspec/SPRINTS.md:75`) has no keys to dispose. `SPRINTS.md:93-94` warns IDs must not be added without a marker/disposition, and `OVERNIGHT-QUEUE.md:20-22` makes ID adoption an owner decision — so this is a blocked, owner-gated fix, not a silent edit.
Correction: add `<!-- id: ... -->` markers to each requirement and reference those IDs in each `traceability.md`; record the owner decision.

### G2 (HIGH) — gate-config is empty/advisory, contradicting gate claims
`openspec/gate-config.json:1-4` = `{"default_mode":"advisory","specs":{}}`. No spec has a mode, so nothing is enforced beyond `openspec validate --strict` syntax. Yet `SPRINTS.md:75` (DoD) and `OVERNIGHT-QUEUE.md:34-43` (gate column: "traceability 0 unhandled", "openspec strict 40/40") present traceability/gate enforcement as real. Correction: populate `specs` for active packages with required mode, or explicitly downgrade the docs to "advisory-only; no spec-level gate".

### G3 (HIGH) — SPRINTS.md under-reports active changes
`openspec/SPRINTS.md:8-12` lists only `alternate-driver-support`. But `strata-parity-baseline/tasks.md:5-8` has four unchecked tasks and `smollm2-cpu/tasks.md:7-8` has two unchecked tasks. The dispatch guide therefore hides open work. Correction: add both changes (state + plan links) to the table, or mark them complete with evidence.

### G4 (HIGH) — Missing sprint-plan.md for all three core changes
`openspec/SPRINTS.md:5-6` states the route lives in each change's `sprint-plan.md`; only `openspec/changes/alternate-driver-support/sprint-plan.md` exists (verified absent for session-resident-activations, smollm2-cpu, strata-parity-baseline). The core sprints are one-line entry/exit notes with no dependencies, feasibility or state:
- `session-resident-activations/sprints/01-layout-and-oracle.md:1`, `02-device-workspace.md:1`
- `smollm2-cpu/sprints/01-real-checkpoint.md:1`
- `strata-parity-baseline/sprints/01-engine-then-surfaces.md:1` (actually S0–S4 phases, not a sprint brief)
Correction: add a `sprint-plan.md` per change with entry criteria, dependencies, exit gate and explicit state (consistent/gap/blocked/unverified).

### G5 (MED) — Test-count contradiction across current docs
- `README.md:51`: "Drop 05 passed 22 default-feature tests and 26 all-feature tests".
- `docs/qa/2026-12-22-resident-activations.md:9`: "22 CPU-only and 21 all-feature tests".
- `docs/qa/2026-12-22-smollm2-cpu.md:3`: "22 default tests passed; 23 all-feature tests passed and one explicitly skipped".
Three different current all-feature totals. These look like per-drop snapshots but are written as verified results without a HEAD/test-command receipt. Correction: attach the exact command + HEAD and label as historical snapshot, or reconcile to one current count.

### G6 (MED) — "No GitHub Actions workflow is registered" is false at HEAD
`docs/qa/2026-12-22-smollm2-cpu.md:3` says no workflow is registered, but `.github/workflows/cuda-nvdriver.yml` exists at HEAD (manual-dispatch, self-hosted, explicitly "NOT the PR gate", lines 1-8). Correction: qualify as "no automatic/PR-gate workflow; one manual nvdriver workflow is registered".

### G7 (MED) — OVERNIGHT-QUEUE numbers, path and outputs are stale/absent
- `openspec/OVERNIGHT-QUEUE.md:21` "39 pre-existing packages" and `:34` "40/40"; HEAD has **41** change packages (`openspec/changes/*` dirs).
- `:48` hardcodes a `cd` into a different checkout of this repo.
- Outputs referenced at `:34-43,9` do not exist in HEAD: no `openspec/proposals/` dir, no `scripts/check-openspec-branch.sh`, no `scripts/nvdriver/`, no `ops/ci/nvdriver-lane/evidence-template.md`.
The file is honestly labelled "documented, not armed" (`:3`), so this is state, but the run recipe would fail as written. Correction: recompute counts, fix the `cd`, and mark every output as to-be-created.

### G8 (MED) — DIGEST-FOLLOWUPS.md is unrelated-repo contamination
Every open item in `docs/DIGEST-FOLLOWUPS.md:6-16` concerns other projects (N102, N161, Epsilon, Omega, N110, Alpha, Zeta, N165, N152, N104), dates Sep–Dec, with no RUSTILIO link; `:14-15` also have corrupted formatting (unbalanced `**` and quotes). This is not this repo's backlog and misleads triage. Correction: relocate to the owning Mission Control repo (no deletion per constraints) or scope it explicitly as external; repair the two malformed lines.

### G9 (LOW/MED) — smollm2-cpu cannot be signed off; delivery evidence is external
`openspec/changes/smollm2-cpu/tasks.md:7` (fresh authenticated clone archive verification, "evidence lives outside the commit") and `:8` (RedEye/central DevGate) remain unchecked; `traceability.md:11` confirms no central gate. The package's local requirements are met but package state is externally BLOCKED. Correction: encode BLOCKED-with-named-blocker in a sprint-plan; do not let checked boxes imply sign-off.

### G10 (LOW) — session-resident-activations hardware exit unmet but tasks all checked
`sprints/02-device-workspace.md:2` sets a hardware exit ("approved device run with actual metrics and zero exit"). `tasks.md:14` only tasks *recording the outcome* and is checked; `docs/qa/2026-12-22-resident-activations.md:14-15` confirms `check-cuda 0` exited 1 (no device). A reader can mistake all-`[x]` for hardware done. Correction: add an explicit open `[ ] hardware` task or a `BLOCKED` state line.

### G11 (LOW) — parity ledger wording drifts and cannot be revalidated locally
`docs/parity/strata-v0.2.38.md:3` calls itself a "Private working inventory" though it is committed to a shared repo (decide handling); `:46` Inkling row is a dense run-on mixing verified results and recorded raw K-conv mismatches, hard to audit. External facts (`:5` 33 assets / 113 TSV entries / hashes) are unverifiable offline — treated as unverified, not passed. Correction: split the Inkling row into verified vs mismatch sub-bullets; resolve the "private" label.

## Contradictions / drift ledger (quick)
- All-feature test totals: `README.md:51` (26) vs `qa/...resident...:9` (21) vs `qa/...smollm2...:3` (23).
- CI existence: `qa/...smollm2...:3` (none) vs `.github/workflows/cuda-nvdriver.yml` (exists).
- Package count: `OVERNIGHT-QUEUE.md:21,34` (39/40) vs HEAD 41.
- Active-change list: `SPRINTS.md:10-12` (1) vs open tasks in 2 more core packages.
- Gate enforcement: `gate-config.json` (advisory, empty) vs `SPRINTS.md:75`, `OVERNIGHT-QUEUE.md:34`.

## Missing documents identified
- `sprint-plan.md` for session-resident-activations, smollm2-cpu, strata-parity-baseline.
- `openspec/proposals/tree-inventory/*` and `scripts/nvdriver/*`, `scripts/check-openspec-branch.sh`, `ops/ci/nvdriver-lane/evidence-template.md` (queue outputs).
- No standalone QA receipt for the `strata-parity-baseline` package itself (it cites the parity ledger, not a run).
- No top-level roadmap/status index that ties Drop 02→05 evidence to current docs (README points at `docs/architecture.md` but there is no drop ledger).

## Positive findings (verified)
- README/architecture/claude-code consistently cap claims: "roadmap goals, not shipped features"; CUDA "compilation and assembly, not device execution" (`README.md:5,52-53`, `architecture.md:8-10`).
- Fail-closed contract stated consistently (`architecture.md` backend bullet, `README.md:44`, `SPRINTS.md:33-34`).
- SmolLM2 doc pins exact revision/hashes/toolchain/versions and declares oracle-not-run fallback (`docs/smollm2.md`), matching QA receipts.

## Limitations of this audit
- No network: upstream Strata release/feed facts in `docs/parity/strata-v0.2.38.md` are not revalidated. No hardware: CUDA device parity remains the docs' own "blocked".
- No tests/builds run (forbidden), so current test counts are not independently reproduced; conflicts reported from doc text only.
- Scope is k='core' only; qwen/inkling/research/driver packages audited by other keys (their docs are referenced here only for existence, all present).

## Coverage table (32/32)
| `path` | status | evidence / issue |
| --- | --- | --- |
| `README.md` | reviewed | Conservative claims; line 51 test counts conflict (G5) |
| `docs/DIGEST-FOLLOWUPS.md` | reviewed-gap | Unrelated-project contamination, malformed 14-15 (G8) |
| `docs/architecture.md` | reviewed | Consistent boundary/claims; no gap found |
| `docs/claude-code.md` | reviewed | Correct gate guidance; references exist |
| `docs/parity/strata-v0.2.38.md` | reviewed-partial | Ledger sound; external facts unverified, row 46 dense (G11) |
| `docs/qa/2026-12-22-resident-activations.md` | reviewed | Honest hardware-negative; count 21 conflicts (G5,G10) |
| `docs/qa/2026-12-22-smollm2-cpu.md` | reviewed-gap | CI "none" false at HEAD; count 23 (G5,G6) |
| `docs/smollm2.md` | reviewed | Pinned, reproducible, fallback stated; no gap |
| `openspec/OVERNIGHT-QUEUE.md` | reviewed-gap | Stale 39/40, bad cd, absent outputs (G7) |
| `openspec/SPRINTS.md` | reviewed-gap | Under-reports active changes, no sprint-plans (G3,G4) |
| `openspec/changes/session-resident-activations/design.md` | reviewed | Internally consistent with spec |
| `openspec/changes/session-resident-activations/proposal.md` | reviewed | Scope bounded; consistent |
| `openspec/changes/session-resident-activations/specs/resident-fp32-pipeline/spec.md` | reviewed-gap | No requirement IDs (G1) |
| `openspec/changes/session-resident-activations/sprints/01-layout-and-oracle.md` | reviewed-partial | One-line entry/exit; no deps/state (G4) |
| `openspec/changes/session-resident-activations/sprints/02-device-workspace.md` | reviewed-gap | Hardware exit unmet vs all-checked tasks (G10) |
| `openspec/changes/session-resident-activations/tasks.md` | reviewed-gap | All `[x]` hides unverified hardware |
| `openspec/changes/session-resident-activations/traceability.md` | reviewed-partial | Prose map, no requirement IDs; RedEye absent |
| `openspec/changes/smollm2-cpu/design.md` | reviewed | Risks enumerated; consistent |
| `openspec/changes/smollm2-cpu/proposal.md` | reviewed | Clear narrow scope |
| `openspec/changes/smollm2-cpu/specs/smollm2-cpu/spec.md` | reviewed-gap | No requirement IDs (G1) |
| `openspec/changes/smollm2-cpu/sprints/01-real-checkpoint.md` | reviewed-partial | One-line brief; no plan (G4) |
| `openspec/changes/smollm2-cpu/tasks.md` | reviewed-gap | 2 open external blockers (G9) |
| `openspec/changes/smollm2-cpu/traceability.md` | reviewed | Good evidence detail; no central gate admitted |
| `openspec/changes/strata-parity-baseline/design.md` | reviewed | Program design sound |
| `openspec/changes/strata-parity-baseline/proposal.md` | reviewed | "eight tracks" matches 8-row family table |
| `openspec/changes/strata-parity-baseline/specs/parity-evidence/spec.md` | reviewed-gap | No requirement IDs (G1) |
| `openspec/changes/strata-parity-baseline/sprints/01-engine-then-surfaces.md` | reviewed-partial | S0-S4 phases, not a sprint brief (G4) |
| `openspec/changes/strata-parity-baseline/tasks.md` | reviewed-gap | 4 open tasks; omitted from SPRINTS (G3) |
| `openspec/changes/strata-parity-baseline/traceability.md` | reviewed | Maps IDs to ledger; no IDs in spec |
| `openspec/gate-config.json` | reviewed-gap | Empty/advisory vs gate claims (G2) |
| `tests/sdk/requirements-anthropic.txt` | reviewed | Pinned deps; unverifiable offline (limitation) |
| `tests/sdk/requirements-openai.txt` | reviewed | Pinned deps; unverifiable offline (limitation) |
