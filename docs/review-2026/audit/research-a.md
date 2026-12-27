# Research-a audit — alternate-driver-support research index and docs 01–02

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

**Baseline:** pinned revision `188dfdea0f5a984d3d601fccac968eb017c4ef3e` on `research/alternate-driver-support`, read from the committed tree only; later revisions are outside this audit.

## Summary

The three documents are semantically coherent and share one verdict: nvdriver is a research-only, VFIO-only, one-card-at-a-time track, and the proprietary `compute_61` baseline must be captured before any driver swap. Cross-document agreement on the core facts (host boards GP102/GP104 sm_61, GP106 `cuDevicePrimaryCtxRetain` 999 on master, 12.8-vs-12.9 NVRTC drift, fail-closed engine) is strong. The defects are provenance and drift, not analysis: the README's base note and gate finding now contradict the tree they ship in, the per-file word counts are stale, and doc 02 is pinned to an engine revision that does not exist in this repository and whose `src/cuda.rs` line citations no longer resolve. No OpenSpec package is assigned to `research-a`; OpenSpec verdicts for `openspec/changes/alternate-driver-support/` belong to the driver lane, and the README's sprint-status claims are flagged here as cross-references only.

Gap severities below; each gives `path:line` and a concrete correction.

## Ranked gaps

**G1 — High. README base note asserts a file absent that is present at HEAD.**
`docs/research/alternate-driver-support/README.md:9` states the tree has "**no `.guardrails/scope.json`**". `HEAD:.guardrails/scope.json` exists (91 lines, `"api_version": "devgate.scope/v1"`, added in commit `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` "Wire the AIGGP gate overlay and register the size policy"). Correction: delete the "no `.guardrails/scope.json`" clause; state that scope.json is present and that its `skip_dirs` replaces (does not extend) the `.devgate` baseline, so baseline names must be repeated.

**G2 — High. README self-contradiction on `openspec/gate-config.json`.**
`README.md:161-162` says the traceability tool reads `<root>/openspec/gate-config.json`, "which does not exist". But `README.md:13` itself lists `openspec/gate-config.json` as present, and `HEAD:openspec/gate-config.json` exists (4 lines: `{"default_mode":"advisory","specs":{}}`). The absent path is actually `.guardrails/openspec/gate-config.json` (confirmed absent). Correction: rewrite the inert-gate finding to name the real absent overlay path and acknowledge the root `openspec/gate-config.json` now exists (advisory, empty `specs`).

**G3 — High. Doc 02's engine pin is unreachable and every `src/cuda.rs` line citation is stale.**
`02-cuda-path-compatibility.md:4` and `:470` pin the engine at `7e0de4e`. The repo is **not** shallow (112 commits) and `git cat-file -t 7e0de4e` → `fatal: Not a valid object name`; HEAD is `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`. `02:33` describes `src/cuda.rs` as "365 lines"; at HEAD it is **432** lines. Anchors shifted: `CudaContext::new` 61→86, `new_stream` 76→110, `load_module` 67→98, `is_culib_present(driver)` 58→77, `compute_{major}{minor}` 66→91 (semantics still true; only the line numbers moved). Correction: re-pin to a published commit (e.g. `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`) and re-anchor all `src/cuda.rs:NN` and `src/main.rs:NN` citations; or state that `7e0de4e` is not retained and mark the file partial.

**G4 — High. Doc 02 omits a new engine subsystem that falsifies two of its claims.**
At HEAD `src/cuda.rs` delegates NVRTC handling to a new `nvrtc_compat` module (`nvrtc-sel-01..04`) that queries `nvrtcVersion` (`src/nvrtc_compat/mod.rs:62-67`, `discovery.rs:190`) and supports an explicit `RUSTILIO_NVRTC` pin and multi-toolkit selection (`src/cuda.rs:23-52`). This contradicts `02:187` ("Nothing in the engine calls `nvrtcVersion`"), `02:203` ("No `nvrtcVersion` check"), and `02:191`'s quoted error string (`"CUDA NVRTC is not loadable. Install CUDA Toolkit 12.8 NVRTC…"`; the live strings are `"CUDA NVRTC: no libnvrtc candidate found; set RUSTILIO_NVRTC"` at `src/cuda.rs:38` and `"CUDA driver library is not loadable…"` at `:78`). The drift is dated: `docs/qa/2026-12-24-nvrtc-generation-selection.md` postdates these docs. Correction: add a section on `nvrtc_compat` selection/RUSTILIO_NVRTC, delete the "never records version" claim, and update the quoted error strings.

**G5 — Medium. Doc 02's per-call matrix summary miscounts its own table.**
`02:384`: "17 of 22 relevant calls are W or N/A, 5 are R, and exactly 2 are U". Its matrix (`Sec.11`, 25 rows) decomposes as 15 W, 6 R, 2 U, 2 N/A → 23 non-N/A, i.e. **17 W-or-N/A of 23, and 6 R (not 5)**. Correction: "17 W-or-N/A (15 W + 2 N/A) of 25 cells; 6 R; 2 U", or restate as 15 W / 6 R / 2 U / 2 N/A of 23 relevant.

**G6 — Medium. README word-count table is stale at HEAD.**
`README.md:57,61,63`. At HEAD `wc -w`: 01 = **9,532** (README says 9,516); 05 = **10,781** (README says 10,685); 02/03/04 match. Sum = **52,579**, not the stated **52,467** (`README.md:63`). Correction: recompute at the cited commit and record the commit + command, or drop the exact-total claim.

**G7 — Medium. Temporal/provenance anomaly: docs dated before the commit they cite.**
`README.md:3`, `01:3`, `02:3` date the set 2026-12-23; `01:5` and `02:4` pin nvdriver `1980a84` with committer date **2026-12-24 04:45:11 +0100**. A 12-23 document cannot inspect a 12-24 commit. Correction: separate "measurement date" from "pin date" and reconcile (or correct the doc date).

**G8 — Low-Medium. Path drift and ephemeral-source dependency.**
`01:700-705` cite engine files via absolute host paths outside this checkout. All nvdriver citations rest on an ephemeral external clone (`01:16`, `01:684-706`) that is not retained in the repo. Correction: use repo-relative paths for engine files; add a source manifest (commit SHA is recorded — good) and note that nvdriver evidence cannot be re-validated once the external clone is gone.

**G9 — Low. Stale engine README line reference.**
`02:19` cites `README.md:44` for "PTX 8.7"; at HEAD that line is `README.md:52`. Minor; fix while re-anchoring (G3).

## Contradictions

- **README vs tree:** `README.md:9` ("no `.guardrails/scope.json`") vs file present (G1); `README.md:162` ("`openspec/gate-config.json` … does not exist") vs file present and vs `README.md:13` (G2). Both are historical-vs-current drift: README was authored on a pre-overlay base; the overlay landed in `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`.
- **Doc 02 vs current engine:** "nothing calls `nvrtcVersion`" / fixed candidate-list narrative vs the new `nvrtc_compat` selector (G4).
- **Doc 02 internal:** Sec.11 prose counts vs its own matrix (G5).
- **Emphasis (not hard contradiction) between 01 and 02 on GP102 evidence:** `02:13` leans on the dual-GP102 Tesla P40 report as proof "every primitive is already exercised on nvdriver silicon on Pascal", while `01:4.5` stresses that the P40 is "a different board/VBIOS" and that there is "no GP102 GeForce field report and no 580.196.11 GP102 transcript". Both acknowledge the report is PR #545, not master. No correction needed; note the framing difference so a reader does not upgrade branch P40 evidence into host GP102/GP104 support.

## Omissions and missing evidence

- **No retained nvdriver evidence snapshot.** Sec.16 of 01 and Sec.15 of 02 cite an external nvdriver clone only; pins are recorded but the tree is not archived, so downstream revalidation is impossible offline.
- **Doc 02 predates the newest QA evidence.** The "compute_61 never exercised" claim (`02:19`) should be re-checked against the current `docs/qa/` corpus; the newest relevant doc (`2026-12-24-nvrtc-generation-selection.md`) is Ada/mixed-toolkit, so the claim likely still holds, but its cited anchor (`docs/qa/2026-12-22-*`) is no longer the latest and the NVRTC-selection change alters the surrounding narrative.
- **No standalone source/revalidation manifest.** Pins, dates and absolute paths are scattered across README/01/02; a single manifest (repo-relative paths, commit SHAs, retrieval dates, "external — not re-verified here" tags) is missing.
- **README sprint-status claim is unsourced.** `README.md:142` ("Sprint 01 is done. Sprints 02–06 are blocked…") asserts status without citing `tasks.md` / `sprint-plan.md`. Cross-reference for the driver lane; not adjudicated here.

## Documentation drift / historical vs current

- README base-note and gate finding describe a pre-`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (pre-2026-12-25 overlay) tree (G1, G2).
- Doc 02 describes a pre-`nvrtc_compat` `src/cuda.rs` (365→432 lines) (G3, G4).
- README word-count table frozen at an earlier `wc -w` (G6).
- Engine absolute paths and doc-vs-pin dates are stale (G7, G8).

## Research-report internal-consistency pass (per file)

- **README (index).** Verdict, board facts, the GP106-999 failure, the 12.8-vs-12.9 drift, and the "proprietary baseline first" sequencing are internally consistent and match 01/02. Defects are the stale base note (G1/G2) and word counts (G6). Word-count arithmetic is internally self-consistent (deltas 16 + 96 = total 112), so only the source numbers are stale.
- **01-nvdriver-platform.md.** Sections 1–16 are internally coherent and honestly tagged (I/M/D/U). Hazards are well documented (host-global module, 0666 nodes/unpriv profiling Sec.8, risk register Sec.13 R1–R3, H1 time-box and "power-cycle the guest not the host" Sec.15). Planning consequence: Sec.15 H1 is a well-formed falsifiable experiment correctly gated on a stock run first; it is consistent with README and 02. Provenance weaknesses: external-clone-only sources and the 12-23-vs-12-24 date (G7, G8).
- **02-cuda-path-compatibility.md.** Sections 1–15 + appendices are analytically strong and the run-order in Sec.12 (proprietary baseline first; probe before full gate; namespace-launcher caveat) is the correct sequencing and matches 01/README. Defects are the unreachable engine pin and stale line anchors (G3), the omitted `nvrtc_compat` subsystem (G4), the Sec.11 miscount (G5), and one stale README line (G9).

## Invalid commands / procedures

No malformed commands were found that are meant to run in this repo. Every operational command in these documents targets the external nvdriver tree (build/install/rollback/VFIO) or read-only host inspection; none was executed, per scope. Two caveats: `01:700-705` reference a host path that does not match this checkout (G8), and the falsifiable H1 (Sec.15) must only ever run in a disposable VFIO guest with an external `timeout` treated as a stop signal — a hazard the docs already state correctly.

## OpenSpec package verdict

`research-a` is assigned **no** OpenSpec package. The `openspec/changes/alternate-driver-support/` package (2 capability deltas, 6 sprints, traceability) is assigned to the driver lane. The README's cross-references to it (`README.md:37-44`, `:122`, `:142-144`) are noted but not adjudicated here. `docs/parity/strata-v0.2.38.md:20` (DEV-01) correctly records nvdriver as "tracked separately and not acceptance evidence", which is consistent with these research docs' non-claim stance.

## Coverage table

| `path` | status | specific brief evidence or issue/reference |
| --- | --- | --- |
| `docs/research/alternate-driver-support/README.md` | partial | Verdict/sequencing coherent; base note contradicts tree — `:9` claims no `.guardrails/scope.json` though it exists; `:162` claims `openspec/gate-config.json` absent though present and listed at `:13` (G1,G2); word counts stale `:57,61,63` (G6); sprint status `:142` unsourced |
| `docs/research/alternate-driver-support/01-nvdriver-platform.md` | partial (content sound; provenance drift) | Sections 1–16 internally consistent, hazards/risk register strong; external-clone-only sources `:16,:684-706` and absolute external checkout paths `:700-705` (G8); date 12-23 `:3` vs cited commit 12-24 `:5` (G7) |
| `docs/research/alternate-driver-support/02-cuda-path-compatibility.md` | partial (materially stale) | Engine pin `7e0de4e` unresolvable `:4,:470`, `src/cuda.rs` 365→432 lines with stale anchors `:33,:58,:61,:76` (G3); omits new `nvrtc_compat`/RUSTILIO_NVRTC and stale error string `:187,:191,:203` (G4); Sec.11 miscount "5 are R / 22 relevant" vs 6 R / 23 relevant `:384` (G5); stale `README.md:44` anchor `:19` (G9) |

Coverage: 3/3 assigned paths reviewed in full from pinned HEAD.

## Limitations

- External nvdriver citations (all of 01 and most of 02) could not be verified: the external nvdriver clone is outside this task's read scope and no network is permitted. They are treated as unverified pins, not confirmed facts.
- The engine-drift findings (G3/G4) are established against HEAD `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; because `7e0de4e` is not an object in this repository, the exact diff between the doc's intended revision and HEAD cannot be reconstructed — only the current-state mismatch is proven.
- Uncommitted working-tree edits present at audit time were deliberately ignored; findings are for the committed pinned revision only.
