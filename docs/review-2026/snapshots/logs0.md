# logs0 — off-branch audit: Wave-2 run logs (item 15, item 16 loop)

Partition: `gh/queue-wave2` automated-runs, log indices 0–13 (sorted) = **14 unique docs**.
Baseline HEAD: `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (none of these paths exist on HEAD).
Branch tip snapshot read: `gh/queue-wave2` = `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6` (41 commits after lane base `4780c247bbdad709e1384cc27ea1ed7d059163e8`).
All 14 docs are **off-HEAD, branch-only**; `openspec/AUTOMATED-RUN-QUEUE.md` and `RUNNER-CONTRACT.md` likewise live only on the branch.

## What this partition contains
Two blocks, very different value:

1. **One executed item** — `item-15` (NVRTC candidate inventory), real host-side source work with defects fixed and honest NOT_RUN cells.
2. **Thirteen duplicate NOT_RUN records** — `item-16-recheck-2` and `recheck-10…21`, all re-picking the same owner-gated row 16 and reaching the same fixed point. Twenty-two item-16 records total exist; this partition holds a slice of them. The loop itself is the finding.

## Key findings

### F-A: item-15 is real, unshipped source work (highest-value evidence to keep)
`gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-15.md` records concrete code changes to `src/nvrtc_compat.rs`, `src/cuda.rs`, `src/main.rs`, plus `scripts/check-nvrtc-candidates.sh` and `docs/qa/2026-12-24-nvrtc-candidates.md`:
- **F1 fixed** — `RUSTILIO_NVRTC` override was being sorted *before* newest-first ordering, so an explicit older generation could be demoted below a newer discovered one; override is now prepended after ordering and always first.
- **F2 fixed** — an unloadable candidate was dropped silently (`no toolkit produced PTX` with no detail); now retained as `<path>: not loadable as NVRTC (no nvrtcVersion)`.
- **F3 open on the branch (recorded, not changed)** — branch discovery omits `/opt/cuda/lib64`, so this host reports zero candidates while `ldconfig` resolves `libnvrtc.so.12` there. Widening the discovery list "changes selection on every host" and was deliberately deferred to a separate owner-reviewed item; the documented override covers it today. **Closed on current HEAD** (`discovery.rs:137-152` seeds `/opt/cuda` and `/usr/local/cuda`); see the snapshot-vs-HEAD note below.
- NVRTC unit tests grew 3→7 (override precedence, override/dedup interaction, version order, exact report text for populated/empty inventory).
- **Snapshot vs current HEAD (do not conflate):** this item-15 doc is a **snapshot-only inventory** of the branch's pre-hardening selector. The *branch edits* it records (a monolithic `src/nvrtc_compat.rs` plus matching `cuda.rs`/`main.rs` hunks) are branch-only, but the *files themselves* are present and have evolved on current HEAD `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`: `src/main.rs` and `src/cuda.rs` exist, and `src/nvrtc_compat.rs` was split into `src/nvrtc_compat/{mod,discovery}.rs`. HEAD's `src/nvrtc_compat/discovery.rs:68-85` already prepends the override after newest-first ordering (F1) and `:137-152` already seeds the `/opt/cuda` and `/usr/local/cuda` roots (F3). Verify the branch docs against HEAD; do not state that the source files are absent from HEAD.

### F-B: the item-16 recheck loop is a resource sink, already resolved at branch tip
The 13 recheck logs all report: row **16 NOT_RUN**, then rows **16/38/39** as the only unticked rows, "queue unedited", ~45–60 min cadence, `HEAD == origin/work/queue-wave2` each time, one markdown file per run, **zero source bytes** (e.g. `recheck-10` cites `git diff --stat 4780c247bbdad709e1384cc27ea1ed7d059163e8..HEAD` = 11 files +1576/−0, all run logs). Each log restates the same derivation and each **proposes but refuses to apply** a one-line queue edit (moving 16 to owner-gated), because moving a row out of candidate state is an owner policy edit.
- **Divergence (important):** at branch tip `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6` that exact proposed edit **has been applied**: queue rows are now `- [~] 16 … ON HOLD: needs owner-scheduled [dev-host] access; automation must skip` (line 62) and `- [~] 38 … ON HOLD …` (line 117); suggested order now skips 16. So every recheck log's "three unchecked rows 16/38/39, queue unedited" is **stale relative to the tip** it is stored in. The automation loop under-describes its own resolution because each log is a frozen snapshot written before the fix.
- Row **39** remains `- [ ]` ([ci-node] lane), row **40** is `- [x]`. Once 16 and 38 are ON HOLD, automation has effectively no candidate row left; 39 is blocked on an owner toolchain/lint decision.

### F-C: "zero source bytes since 4780c247bbdad709e1384cc27ea1ed7d059163e8" invariant is now false at tip
Every recheck log asserts `git diff --stat 4780c247bbdad709e1384cc27ea1ed7d059163e8..HEAD -- src Cargo.toml .github ops scripts` is **empty**, so re-dispatching the lane would be the forbidden retry. At tip `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6` this is no longer empty: `scripts/qwen36-answer-oracle.py` and `scripts/qwen36-chat-continuation-oracle.py` gained inline `# guardrails-allow PREVENT-003: … token label, not a credential` comments (commit `b576c21244061f3456de01e65c02ccd6b115ad0f`, "Record the [dev-host] freeze in the AIGGP failure registry"). The load-bearing red (`src/quant_codecs.rs:135`, `chunks_exact_to_as_chunks`) is still untouched, so the *retry* conclusion holds for that lint — but the blanket "no source changed" claim the loop leaned on should not be quoted as current fact.

### F-D: stale / repeated-but-narrower claims (treat as unverified at tip)
- Device availability: `recheck-11` onwards establish `/dev/nvidia*` nodes exist and `lspci` shows two Pascal cards (`the GP102 cell [pci-id-0]`, `the GP104 cell [pci-id-1]`, `recheck-21`); `recheck-17` correctly retracts an earlier "no GPU on CPU host" framing. Node presence ≠ working `cuInit` — the logs say so and claim no identity/capability/driver values. Good discipline; do not upgrade these to device results.
- Toolchain: host `rustc 1.97.1`, `clippy 0.1.97`; lane `clippy 0.1.100`. The host clippy **cannot even name** `chunks_exact_to_as_chunks`, so no local gate reproduces the lane red. `Cargo.toml` has no `rust-version` (lane/host unpinned) — the root cause of the version-skew red.
- Lane run `51683259435` (`workflow_dispatch`, `headSha 4780c247bbdad709e1384cc27ea1ed7d059163e8` = branch base, step "Clippy (one documented suppression, see header)") stayed the only run, red, `1m38s`, `2026-12-24T23:04:58Z`; `gh pr checks 2` reports none. Cited SHAs `eced4512ca4dbbcadf330d37af5ed51f8cb6adfa` (recheck-21 view) exist but are behind tip `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6`.
- No approvals anywhere: multiple logs grep for an owner item-16 confirmation artifact and find only the gating text (`AUTOMATED-RUN-QUEUE.md:21,48,62`; `RUNNER-CONTRACT.md:24`). No assumed approval is warranted.

### Obsolete instructions to retire
- The `recheck-10…21` "propose the one-line queue edit" paragraph is obsolete — the edit landed at tip. Do not re-propose it; instead confirm 16/38 stay `[~]`.
- The repeated "zero source bytes since 4780c247bbdad709e1384cc27ea1ed7d059163e8" line should be dropped or scoped to `src/` only (F-C).
- "No GPU on a CPU host" framing (pre-`recheck-17`) is retracted in-partition; do not resurrect it.

### Product implications
- Item-16 CUDA version matrix is **one** of several owner-gated device cells still NOT_RUN — not the only unproduced device evidence blocking an honest device/driver claim. nvdriver C7/C8, the Ada attr-115 and primary-context probes, and the H1–H6 gates are likewise unproduced (cross-partition). It is this row's missing matrix, not the sole blocker. The owner command is two selector invocations (`check-cuda 0`, `check-cuda 1`) emitting `device N: <name>, sm_XY, driver=<summary>, nvrtc=<maj>.<min>`; the cited `src/cuda.rs:92-99` is branch-local — the `check_cuda` entry point is `src/main.rs:87` on HEAD.
- Lane red blocks item 38's "all four CI checks" merge gate; three owner options recur: pin lane toolchain, declare `Cargo.toml rust-version`, or `as_chunks`/documented `#[allow]` at `src/quant_codecs.rs:135` (precedent `src/strata_native_index/gqa.rs:148`).
- NVRTC F3 (`/opt/cuda/lib64` discovery gap) is a small, real usability bug on the branch with a clean override workaround — an owner-scoped follow-up there, and already resolved on current HEAD.

## Manifest (one row per unique doc)

| # | Doc (ref:path) | Status | Note |
|---|---|---|---|
| 1 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-15.md` | EXECUTED (host-only) | NVRTC candidate inventory; F1/F2 fixed, F3 recorded; tests 3→7; device/PTX cells NOT_RUN by contract. Real edits off-HEAD. |
| 2 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-2.md` | NOT_RUN (dup) | 3rd item-16 record; first states Wave 2–5 exhausted; no matrix file. |
| 3 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-10.md` | NOT_RUN (dup) | 11th record; carries ready-to-apply queue-policy diff (not applied then). |
| 4 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-11.md` | NOT_RUN (dup) | 12th; notes `/dev/nvidia*` nodes present; `rust-version` absent. |
| 5 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-12.md` | NOT_RUN (dup) | 13th; `origin/main` advanced `1ca0548a42cb8e37f30d71d1c3a0c0219dda302a`, seen not analysed. |
| 6 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-13.md` | NOT_RUN (dup) | 14th; lane red on `headSha 4780c247bbdad709e1384cc27ea1ed7d059163e8`; ~1927 insertions of logs, 0 source. |
| 7 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-14.md` | NOT_RUN (dup) | 15th; quotes gate grep lines; PR #1→main, #2→research branch. |
| 8 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-15.md` | NOT_RUN (dup) | 16th; `gh run list` single red run; `git diff … src …` empty at its HEAD. |
| 9 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-16.md` | NOT_RUN (dup) | 17th; records row 40 ticked; kernel names `matvec_f32/relu_f32/add_input_f32`. |
| 10 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-17.md` | NOT_RUN (dup) | 18th; **new fact** `ls /dev/nvidia*` present; retracts "no GPU" framing. |
| 11 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-18.md` | NOT_RUN (dup) | 19th; 9th consecutive no-executable row; searches 4 files mentioning item 16, none approves. |
| 12 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-19.md` | NOT_RUN (dup) | 20th; "stop invoking"; lists item-16-mentioning files with paths. |
| 13 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-20.md` | NOT_RUN (dup) | 21st; "adds no analysis"; re-grep for owner confirmation → none. |
| 14 | `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-21.md` | NOT_RUN (dup) | 22nd; `lspci` two Pascal cards + `libcuda.so.580.196.11`; states exact owner `check-cuda 0/1` commands. |

Sampling: item-15 and rechecks 2,10–21 read in full or to tail; rechecks 12–20 read to header + measured-facts tables (bodies are near-identical by design). All 14 accounted for; none sampled blind.

## Limitations
- This partition is a **frozen snapshot** of an automation loop; the branch tip `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6` post-dates and partially resolves it (F-B/F-C), so several per-log claims are stale at the tip and were flagged, not corrected in place (existing files untouched).
- HEAD `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` is a different tree from the branch these logs describe: source citations in item-15 are branch-local, and the files they name exist on HEAD in split/hardened form (`src/nvrtc_compat/` module dir, `discovery.rs:68-85,137-152`). Treat the log cells as snapshot-only unless re-read against HEAD.
- No device, driver, lane, or test command was run here (read-only audit); all gate claims are quoted from the logs, not re-verified. The "22 records" total is from log self-counting, not an independent tally of the whole branch.
- `docs/review-2026/snapshots/logs0.md` is the only file written; no existing file was modified.
