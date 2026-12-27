# Snapshot audit — key `logs4` (Wave-2 queue run logs, item 39 tail)

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

Ref audited: `gh/queue-wave2` (tip `b0d89fc`, "twelfth pass").
HEAD reference: `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (`research/alternate-driver-support`).

## Scope and counts

- 12 unique docs assigned (`automated-runs/` log index 56–67 of the 68 unique-at-queue-wave2 logs).
- All 12 are **absent from HEAD** (`git cat-file -e HEAD:<path>` fails; `automated-runs/` count on HEAD = 0). They are pure off-branch snapshot records, not shipped content.
- Composition: 10 item-39 run/re-check records (`item-39.md` first pass; `item-39-recheck.md` = 2nd pass; `-recheck-2` … `-recheck-9` = passes 3–10), 1 item-40 deliverable log, 1 operating contract.
- Total ~100 KB. Full bodies read (all are small); no sampling needed.
- Rest of the wave (68 logs; `recheck-10`/`-11` = 11th/12th pass) belongs to other keys (`logs3`) and was **not** audited here.

Verification done read-only via git: flagged source line, file presence per ref, `as_chunks` usage counts, `chunks_exact` call sites, `Cargo.toml`, `ci.yml` suppression, `INDEX.md` link count/resolution, queue-row states. CI, `cargo`/`rustc`, `gh`, `.devgate`, and hardware claims could not be reproduced under this task's constraints and are quoted, not confirmed (see Limitations).

## Key findings

### 1. Critical divergence — the whole Wave 2–5 body lives only on `work/queue-wave2`
Every one of these 12 docs, plus the engine code they run against, exists only on `gh/queue-wave2`, never on HEAD or `origin/main`:
- `HEAD` lacks `src/quant_codecs.rs`, `.github/workflows/ci.yml`, `openspec/AUTOMATED-RUN-QUEUE.md`, `docs/research/INDEX.md` (all present on `queue-wave2`).
- Topology: `queue-wave2` is **72 ahead / 3 behind** HEAD and **91 ahead / 4 behind** `origin/main`; merge-base with HEAD is `c4059b55cb74f056844e89f515a4beab4d4f2f66`.
- Files on `queue-wave2` not on HEAD: 68 automated-run logs, 18 test files, 7 `src/` files, 8 `docs/research/`, 4 workflows, the ops lane.

Product implication: items 32–40 (dense engine: `src/quant_codecs.rs`, decoders, `tests/`, CI workflow, evidence index) are "done" only on the queue branch. Anything reading HEAD/main sees none of it, and `main` has 4 commits `queue-wave2` lacks — the item-38 reconciliation is genuinely outstanding, not ceremonial.

### 2. Item 39 is an unsatisfiable automated row — 10 passes, same red (12 at branch tip)
- The gate is "green run recorded". The single measured lane run is `51683259435` (`CI`, `workflow_dispatch`, head `4780c247bbdad709e1384cc27ea1ed7d059163e8`, **failure**, 1m38s), failing **only** at Clippy: `error: using chunks_exact with a constant chunk size` at `src/quant_codecs.rs:135:25`, lint `clippy::chunks_exact_to_as_chunks` under `-D warnings` (`item-39.md:61-70`).
- Root cause is toolchain drift + no MSRV floor: lane rustc/clippy `1.100.1`/`0.1.100` vs host `1.97.1`/`0.1.97`, where the lint does not exist; `Cargo.toml` declares no `rust-version`. Verified: `Cargo.toml` on `queue-wave2` has only `name`/`edition=2024`, no `rust-version`; `.github/workflows/ci.yml:83-84` suppresses only `clippy::needless_range_loop`.
- Every recheck proved the four build inputs (`src/`, `Cargo.toml`, `Cargo.lock`, `.github/`) are byte-identical to the red-run head, which is the justification for "record, don't retry" (`AUTOMATED-RUN-QUEUE.md` hard rule).
- Fix was progressively bounded: passes 3–8 wrongly called it a **one-line** fix; pass 9 (`recheck-8.md:61-117`) disproved that — the lane lints `--all-targets`, so it is an **8-site / 7-file** change (1 `src/`, 6 tests). Pass 10 (`recheck-9.md:63-93`) reproduced the exact red on clippy `0.1.100` and verified the 8-site set clean with identical test counts (498/0/106).

Verified by me: `src/quant_codecs.rs:135` still reads `blocks.chunks_exact(Q2_0_BLOCK_BYTES)`; `as_chunks` is used 61× in `src/`; the claimed test sites exist at their stated lines (`tests/dense_ffn_slice.rs:87`, `iq1_m_decoder.rs:667`, `iq1_s_decoder.rs:438`, `iq2_xs_decoder.rs:357`, `q4_k_row_proof.rs:306`, `support/dense_slice.rs:142,580`). The 8-site set is real.

Actionable: apply the 8-site `as_chunks` fix (`.iter()` form on the two `dense_slice.rs` rows) and dispatch `ci.yml` once, or **mark row 39 `[~] ON HOLD` like 38** so the 45-min selector stops offering it. Queue file at tip still shows `- [ ] 39` (line 118).

### 3. Obsolete / contradictory instruction — the evidence index (item 40) is stale on item 39
`docs/research/INDEX.md` (the item-40 deliverable) persists the pre-dispatch belief:
- `INDEX.md:133` "Item 39 has no log: it is still OPEN"; `:42` and `:187` (G-07) say it "needs a PR/trigger route" and "needs D-04 and D-10 first".
- These contradict `item-39.md:101-122`, which **measured** that `gh workflow run ci.yml --ref work/queue-wave2` worked and corrected item 38's "dispatch unavailable" claim, and that the lane runner `[ci-node]-rustilio` was online.
- So D-04 (trigger route) and D-10 (lane image) are over-stated as blockers; the real blocker is only the Clippy fix. `item-40.md` also lists row 38 as "unchecked / BLOCKED" while queue line 117 now marks it `[~] ... ON HOLD`.

Actionable: revise `INDEX.md` G-07/D-04/D-10 to reflect that the lane dispatched successfully and only the Clippy fix remains. (Independent check: `INDEX.md` has 102 links and 0 missing against the tree, matching `item-40.md:55-77` — the link gate is honest; the status content is what drifted.)

### 4. Evidence not to lose
- **Run `51683259435`**: one measured lane result; fmt, both test suites, and toolchain probe passed; Clippy failed; release build / fixture CLI / native-index / workflow-lint steps skipped (`item-39.md:47-57`).
- **Build-input byte-identity** tables across passes prove re-dispatch is a pure retry (e.g. `recheck-9.md:35-40`, sha256 of `git ls-tree` for src/Cargo.toml/Cargo.lock/.github identical at `4780c247bbdad709e1384cc27ea1ed7d059163e8` and each head).
- **8-site fix table** with file:line replacements (`recheck-8.md:93-110`) — the concrete owner task.
- **Item 16 host probe** (`item-39-recheck.md:93-115`): the unattended runner host enumerates two **Pascal** GPUs — the GP102 cell `[pci-id-0]`, the GP104 cell `[pci-id-1]` — with `libcuda.so.580.196.11` and `/dev/nvidia*` present. This is **not** the 16 GiB Ada product GPU (sm_89) in the project's [workstation] notes; item 16's matrix run here would exercise sm_61, and no capability/driver value was claimed. Device cells remain `NOT_RUN`; blocker is owner confirmation, not missing hardware.
- **Local gate block** repeated identically every pass (expected: docs-only): fmt pass; `cargo test` 193/0; `--all-features` 305/0/106 ignored; clippy pass under 0.1.97; release build pass; `openspec validate --all --strict` 41/41 (CLI 1.13.0).
- **DevGate (recorded, not green)**: guardrails-scan clean (1669 `PREVENT-013` unwrap warnings in `tests/support/loopback.rs`); semantic-scan is a *tooling* failure when `node_modules/typescript` is absent (evaluates nothing); silent-success skipped (no families enabled); schema-health skipped (no DB); `failure_registry_check` FAIL on a **pre-existing open incident** (`FAIL-b6334b72`, empty `fix_commit`, the [workstation] hard-freeze); `regression_check` FAIL on pre-existing `ops/ NOT IN SIZE-GATE SCOPE`.

### 5. Process gap — the runner contract has no loop-breaker
`RUNNER-CONTRACT.md` specifies a 45-minute loop expiring "2026-12-25 morning", a lock, one item/run, skip 16 and 38-on-hold, and "a clean stop is better than an invented result" — but gives **no rule** for a selectable row whose gate stays red across N passes. That omission is what produced 10–12 near-identical logs. Actionable: add "if a selectable row's gate is still red after one recorded pass, mark it ON HOLD and escalate" to the contract.

## Repetitive evidence grouped
Passes 3–10 (`recheck-2` … `recheck-9`) repeat four measurements almost verbatim: (a) only run = `51683259435`, failure at Clippy; (b) four build inputs byte-identical to the red head; (c) `src/quant_codecs.rs:135` unchanged; (d) host vs lane toolchain gap. Increments: pass 3 corrects a prior "only docs changed" claim (5 non-doc paths, none lint inputs); pass 4 confirms `as_chunks` compiles on both toolchains; pass 6 first runs DevGate scanners; pass 8 (recheck-7) re-runs scanners; pass 9 discovers the fix is 8 sites; pass 10 verifies it on clippy 0.1.100. Item 40 is the only "DONE" row; its ledger is stale (finding 3).

## Manifest — one row per unique doc

| Ref:path | Status | Note |
| --- | --- | --- |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39.md` | EXECUTED / RED (1st pass) | Actually dispatched lane run `51683259435`; failed at Clippy `chunks_exact_to_as_chunks`; corrected item-38's "dispatch unavailable" claim (dispatch works via `workflow_dispatch` on branch). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck.md` | BLOCKED (2nd pass) | Root-blocker analysis; item-16 Pascal-GPU host probe (the GP102 and GP104 cells, not the Ada product GPU); recommends owner sweep. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-2.md` | BLOCKED (3rd pass) | Corrects prior "only docs changed" → 5 non-doc paths (none lint inputs); recommends ON HOLD. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-3.md` | BLOCKED (4th pass) | `as_chunks` one-line verified to compile on 1.97.1 and 1.100.1 (feasibility only). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-4.md` | BLOCKED (5th pass) | Tree-hash proof inputs byte-identical; dispatch available but unjustified (pure retry). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-5.md` | BLOCKED (6th pass) | First DevGate run: clean/skipped except two pre-existing reds (freeze incident, `ops/` scope). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-6.md` | BLOCKED (7th pass) | semantic-scan tooling-fails without `node_modules/typescript`; 35 commits docs-only. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-7.md` | BLOCKED (8th pass) | Same red re-measured; loop note #8. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-8.md` | BLOCKED (9th pass) | **Key:** one-line fix disproved; complete 8-site/7-file set measured on clippy 0.1.98. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-9.md` | BLOCKED (10th pass) | 8-site set verified clean on clippy 0.1.100; tests 498/0/106 identical — fix fully characterized. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-40.md` | DONE (deliverable) | Wrote `docs/research/INDEX.md` + ledger; 102 links/0 missing (independently confirmed). Ledger is stale on item 39 (see finding 3). |
| `gh/queue-wave2:docs/qa/automated-runs/RUNNER-CONTRACT.md` | OPERATING SPEC | 45-min loop, expire 2026-12-25 morning, lock + one-item rules; **no loop-breaker** for an unsatisfiable selectable row. |

## Limitations

- Read-only git only. I did **not** run `gh`/CI, `cargo`/`rustc`, DevGate scripts, or any hardware probe; all toolchain-version, CI-run, DevGate, and `lspci` claims are quoted from the docs, not reproduced. File/line content, branch topology, `as_chunks`/`chunks_exact` sites, `Cargo.toml`, `ci.yml`, `INDEX.md` links, and queue-row states **were** verified against the tree.
- Only the `logs4` partition was audited; sibling logs (`logs0`–`logs3`, incl. the 11th/12th pass) were not read in body. Branch tip having 11th/12th pass records confirms the loop continued past the tenth pass; row 39 is still `[ ]` at tip.
- The docs describe deletions/reverts (the 8-site probe, `rustup 1.100.0` install) that leave no committed trace; their "reverted" claims are taken at face value.
- No approvals implied: the recurring owner recommendations (apply 8-site fix, mark 39 ON HOLD, revise INDEX) are recorded options, not decisions.
