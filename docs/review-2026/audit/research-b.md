# Audit — alternate-driver-support research 03–05

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

**Base:** `research/alternate-driver-support` @ `188dfdea0f5a984d3d601fccac968eb017c4ef3e`. This is the historical review pin; later revisions are outside this audit.
All three documents were read in full from pinned `HEAD` via `git show`; uncommitted
working-tree edits (04-ci-runner-infra.md, README.md, tasks.md, tests/driver_lane_policy.rs)
were ignored. External sources cited by the documents (`nvdriver` @ `1980a84`,
`infra-info` @ `325374f`, an external nvdriver clone, external infra checkouts) are not present or
verifiable in this environment and were not executed or fetched. No command in any
document was run.

**Verdict:** the three documents are unusually honest and internally rigorous for research
notes, but they were written against a different tree state (2026-12-23, commit `7e0de4e`)
and are **stale against the pinned revision in ways that change their planning conclusions**. The
central problem is not quality; it is that 03/04/05 still describe an empty or Phase-0 tree
while the pinned revision carries the implemented package, driver probe, guardrail overlay and a real Ada
device-parity run. A reader revalidating the documents against HEAD will hit direct
contradictions.

---

## Ranked gaps

### G1 — HIGH — 03 claims the OpenSpec package/IDs do not exist; they do
`03-engine-integration-design.md:82` (E23: "26 directories … none named for this work"),
`:981-982` ("Nothing in `openspec/changes/` corresponds to this work yet"), and the whole
`drv-detect … drv-report` table at `:987-996`.
**Evidence at HEAD:** `openspec/changes/alternate-driver-support/` contains proposal,
design, tasks, `sprint-plan.md`, two spec deltas, six sprint briefs and `traceability.md`;
there are 18 `<!-- id:` markers; `openspec/gate-config.json` exists.
**Concrete correction:** add a dated status note (as 05 does) and rewrite E23/E24; replace
the proposed `drv-detect`-style IDs with the landed `drv-sel-01..06` / `drv-lane-01..06`, or
mark the proposed namespace explicitly superseded.

### G2 — HIGH — 04 treats CI wiring as current that is absent at HEAD
`04-ci-runner-infra.md:8` (HEAD `7e0de4e`), `:48` and `:80` (engine `docs/ci.md`:11-23),
`:103-104` (`ci.yml`:27), plus all of Sec.1.3 and Sec.10.
**Evidence at HEAD:** only `.github/workflows/cuda-nvdriver.yml` exists; there is no
`docs/ci.md`, `ci.yml`, `specs.yml`, `drift-scan.yml`, `secret-validation.yml` or
`guardrails-compliance.yml`. Those live on the wiring branch, as 05's Base note
(`05-spec-guardrails-aiggp.md:64-72`) states and 04 never does.
**Concrete correction:** add the same base note to 04 and mark Sec.1.1/Sec.1.3/Sec.10 as
wiring-branch state, or retarget the current-state sections to `cuda-nvdriver.yml`.

### G3 — HIGH — 05 is written as Phase 0 but HEAD is Phase 1
`05-spec-guardrails-aiggp.md:25-26` ("Twelve requirements, heading-only"), `:88` ("0
`<!-- id:` markers … all 39 packages heading-only"), `:215`, `:396` ("Phase 0 — this drop
(recommended)"), `:45` (gate-config "does not exist").
**Evidence at HEAD:** 41 packages, 42 `spec.md`, 18 ID markers, `openspec/gate-config.json`
present, `pattern-rules.json` and `spec-dispositions.json` landed, `tests/driver_lane_policy.rs`
landed (130 lines). Phase 1 has already happened.
**Concrete correction:** mark Phases 0/1/2 with their realized state and dates; update counts
to 41 packages / 42 specs / 18 IDs; state that D-1 is adopted and D-2 chose
`openspec/gate-config.json` (advisory).

### G4 — HIGH — 05 contradicts itself on `.devgate`/`.gitmodules`
`05-spec-guardrails-aiggp.md:87` asserts "`.gitmodules:1-3` names `DevGate-Agentic-Framework`
and `.devgate` is a tracked gitlink (`git ls-files -s .devgate` → mode `160000`)", repeated at
`:1232`. Its own Base note at `:64-72` says the opposite for this tree (`.devgate` untracked,
`docs/ci.md`/`scope.json` absent).
**Evidence at HEAD:** `.gitmodules` does not exist (`git show HEAD:.gitmodules` → fatal);
`.devgate` is not tracked.
**Concrete correction:** delete the gitlink assertion or scope it explicitly to
`work/native-gates-and-bench`; restate D-3 as moot on a tree with no submodule.

### G5 — MEDIUM-HIGH — "device execution unverified" is stale vs HEAD QA evidence
03 relies on `docs/architecture.md` (C10, `:172-179`) and 05 on `README.md:45` + parity
`DEV-01` (`05:847-856`) to argue no device run exists.
**Evidence at HEAD:** `docs/qa/2026-12-24-cuda-device-parity.md` records real Ada
`sm_89` execution: `check_cuda_rc=0`, `CUDA parity PASS`, zero deltas; a second note
(`2026-12-24-nvrtc-generation-selection.md`) records a mixed-toolkit cell. The cited
`README.md:53`, `docs/architecture.md:9` and `docs/parity/strata-v0.2.38.md:20` are themselves
stale against those notes.
**Consequence:** the honest current statement is "no nvdriver run and no Pascal run; Ada
fixture execution on the proprietary driver now exists." This does not invalidate 03/04's
nvdriver/Pascal non-claims, but it invalidates their blanket "no device execution" wording.
**Concrete correction:** re-pin 03 C10/Sec.10.2/Sec.14.4 and 05 Sec.8.2 to the narrower claim, and
raise a separate correction for README/architecture/parity.

### G6 — MEDIUM — exact PASS-string literals are wrong
`04-ci-runner-infra.md:27,165,879` quote `CUDA parity PASS (atol=1e-5, rtol=1e-5)`; 03 uses
`atol=1e-05`.
**Evidence at HEAD:** `src/main.rs:89-90` defines `ATOL/RTOL = 1e-5` and `:176` prints
`{ATOL}`/`{RTOL}`, which formats as `0.00001`; the QA note shows
`atol=0.00001, rtol=0.00001`.
**Concrete correction:** quote the stable regex `^CUDA parity PASS ` (which 04's workflow
already uses) and drop the literal, or fix it to `0.00001`.

### G7 — MEDIUM — 04's nightly workflow was not adopted
`04-ci-runner-infra.md:1010` ("runs on demand and nightly") and `:1030`
(`cron: '17 6 * * *'`).
**Evidence at HEAD:** `.github/workflows/cuda-nvdriver.yml` is `workflow_dispatch` only and
its header explicitly forbids a schedule before a runner exists.
**Concrete correction:** reconcile Sec.8 with the adopted manual-only posture; describe nightly
as deferred until a `gpu-nvdriver` runner exists.

### G8 — MEDIUM — NVRTC-12.8 pin is superseded by generation selection
`04-ci-runner-infra.md:83,150,439,855` treat NVRTC 12.8 as the gate requirement.
**Evidence at HEAD:** `src/nvrtc_compat/discovery.rs:14` adds `RUSTILIO_NVRTC` and
`src/cuda.rs:23-44` selects a driver-accepted generation; the QA cell uses CUDA 12.4/13.1.
**Concrete correction:** state "a driver-accepted libnvrtc explicitly pinned via
`RUSTILIO_NVRTC`"; keep 12.8 as one supported generation, not the only one.

### G9 — MEDIUM — 03's test matrix and command do not match the landed tests
`03-engine-integration-design.md:719-980` specifies T1–T22 (22 tests) and `:1151` says
`cargo test --locked driver::` runs them.
**Evidence at HEAD:** `tests/driver.rs` has 16 tests (`tasks.md` item 1.4); `cargo test
driver::` filters by test-name substring and will not select an integration binary's
functions — the correct invocation is `cargo test --test driver`.
**Concrete correction:** re-pin the count; replace the command; mark T14/T19/T21/T22
coverage as partial/unverified unless mapped to landed tests.

### G10 — LOW-MEDIUM — 05 cites a missing file
`05-spec-guardrails-aiggp.md:1021` cites
`docs/qa/2026-12-24-smollm2-cpu-benchmark.md`.
**Evidence at HEAD:** the file is `docs/qa/2026-12-22-smollm2-cpu.md`; no 2026-12-24
SmolLM2 benchmark doc exists.
**Concrete correction:** fix the path.

### G11 — LOW — stale pins in 03's evidence ledger
`03-engine-integration-design.md:75,115` say `cuda = ["dep:cudarc"]`; `:79` says
`src/cuda.rs` is 365 lines.
**Evidence at HEAD:** `Cargo.toml:9` is `cuda = ["dep:cudarc", "dep:libloading"]`;
`src/cuda.rs` is 432 lines. D8's "≤15 added lines / ~380" no longer describes the result.
**Concrete correction:** re-pin E16/E20 and rewrite D8's size arithmetic.

### G12 — LOW — 05's rule text differs from the committed rule file
`05-spec-guardrails-aiggp.md:527-575` shows inline `<!-- guardrails-allow -->` and a
case-sensitive `forbidden_context`.
**Evidence at HEAD:** `.guardrails/prevention-rules/pattern-rules.json` uses an `allow_note`
field and `(?i)` in DRV-002's `forbidden_context`.
**Concrete correction:** update Sec.5.1 to the committed shape, or record the drift.

### G13 — LOW — absolute host paths make citations unrevalidatable
`04-ci-runner-infra.md:7-11` (and 03's external nvdriver clone) use absolute paths that do not
exist here.
**Concrete correction:** add a revalidation appendix with repo-relative anchors plus the
cited commit hashes, and mark every external source unverified.

---

## Contradictions

1. **Within 05:** Sec.1 (`:87`) asserts a tracked `.devgate` gitlink / `.gitmodules`; its Base
   note (`:64-72`) and HEAD say neither exists. (G4)
2. **Between 04 and 05:** 04 cites engine `docs/ci.md` as current; 05's Base note says
   `docs/ci.md` is absent on this tree. (G2)
3. **Tree vs HEAD evidence docs:** README:53 / architecture:9 / parity DEV-01 say no device
   execution; `docs/qa/2026-12-24-*` records a green Ada run. (G5)
4. **05 Phase-0 prose vs landed Phase-1 package** (`:25-26` vs 18 IDs / 41 packages). (G3)
5. **03 proposed IDs (`drv-detect…`) vs landed IDs (`drv-sel-*`, `drv-lane-*`).** (G1)

## Omissions / missing documents

- `docs/ci.md` — 04's primary lane document does not exist at HEAD, so 04's Sec.1.1/Sec.1.3/Sec.10
  cannot be validated on this tree. 05 acknowledges this; 04 does not.
- `docs/qa/2026-12-24-smollm2-cpu-benchmark.md` — cited by 05, absent (G10).
- 04 Sec.7.1's G3 gap (`compile-ptx` hardcoded to `compute_89`) should be re-checked against
  HEAD before being repeated; the document itself flags it as an open owner decision (D5).
- No document records the 2026-12-24 Ada device run as the resolution of its own
  "never executed" statements; the research series and the QA notes are not cross-linked.

## Invalid or unverifiable commands

- `cargo test --locked driver::` (03:1151) — likely vacuous; use `cargo test --test driver`.
- 05 Sec.9.2/Sec.16 DevGate commands (`spec_traceability.py`, `spec_gap_scan.py`,
  `guardrails-scan.mjs`, `silent-success-scan.sh`) need an untracked `.devgate` plus the
  wiring overlay and are `NOT_RUN` here; 05 partly says so, 03 does not.
- 04 Sec.6.4 `git clone https://github.com/nvdriver/nvdriver`, `sh tools/validate_all.sh
  --offline`, `python3 tools/install_preflight.py` — network/external-tree dependent; not
  runnable offline and not executed in this audit.

## Per-document semantic verdict

- **03-engine-integration-design.md** — Strong, honest, self-consistent design record. The
  probe/approach analysis and test-kill matrix are high quality. Main defects are staleness
  (E16/E20/E23, IDs, test count/command) and a blanket "no device run" claim now contradicted
  by the Ada QA note. State: reviewed; corrective updates needed.
- **04-ci-runner-infra.md** — Highest operational value, but written against a tree that is
  not HEAD and without 05's base note. Host-shape reasoning and stop conditions remain sound.
  Defects: missing CI files, nightly-not-adopted, NVRTC-12.8 pin superseded, PASS literal
  wrong. State: reviewed; base note and revalidation required.
- **05-spec-guardrails-aiggp.md** — Most self-aware (base + tree-growth notes) and its
  guardrail honesty (rules that cannot fire) is excellent. Still superseded by Phase-1
  landing and internally contradicted on `.devgate`. State: reviewed; Phase/status rewrite
  needed.

## Limitations

- External citations (`nvdriver` @ `1980a84`, `infra-info` @ `325374f`, an external nvdriver clone,
  external infra checkouts) were not present and were not fetched or executed.
- No command from any document was run (offline, read-only).
- The OpenSpec package and code were inspected only to test 03/04/05 claims; a full package
  semantic audit is a separate key's report.
- Working-tree modifications were deliberately ignored; all findings are against pinned HEAD.

## Coverage

| `path` | status | specific brief evidence or issue/reference |
| --- | --- | --- |
| `docs/research/alternate-driver-support/03-engine-integration-design.md` | reviewed | 1,239 lines read at HEAD; strong design/evidence ledger; E16/E20/E23 stale (package+IDs now exist; cuda.rs 432 lines); T1–T22 vs 16 landed tests; `cargo test driver::` likely vacuous (03:1151) |
| `docs/research/alternate-driver-support/04-ci-runner-infra.md` | reviewed | 1,566 lines read at HEAD (pinned; worktree copy modified and ignored); operational depth high; assumes docs/ci.md+ci.yml+specs.yml present (absent at HEAD; only cuda-nvdriver.yml); nightly cron (04:1030) not adopted; NVRTC-12.8 pin vs RUSTILIO_NVRTC; PASS literal `1e-5` vs actual `0.00001` |
| `docs/research/alternate-driver-support/05-spec-guardrails-aiggp.md` | reviewed | 1,239 lines read at HEAD; best self-awareness (base+growth notes) but Phase-0 text superseded by Phase-1 landing (18 IDs, 41 packages); Sec.1 gitlink claim contradicts its own base note and HEAD; cites missing docs/qa/2026-12-24-smollm2-cpu-benchmark.md |
