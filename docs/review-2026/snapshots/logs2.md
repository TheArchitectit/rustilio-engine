# Snapshot `logs2` — queue-wave2 automated-run logs (items 22–33c)

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

- **HEAD verified:** `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (branch `research/alternate-driver-support`).
- **Ref audited:** `gh/queue-wave2` (off-branch). These 14 docs are **unique to that branch**; `HEAD` contains **0** files under `docs/qa/automated-runs/`. Nothing here is shipped.
- **Partition key:** `logs2` = sorted-index 28–41 of 68 logs → items 22,23,24,25,26,27,28,29,30,31,32,33a,33b,33c.
- **Counts:** 14 docs, 0 overlap with HEAD, 0 needing diff-vs-HEAD (all new). Waves: 2×5 (22–26), 3×5 (27–31), 4×4 (32,33a–c).
- **Method:** `git show` full reads; read-only cross-checks of `openspec/AUTOMATED-RUN-QUEUE.md`, `src/gguf.rs`, and `docs/research/alternate-driver-support/02-cuda-path-compatibility.md`. No `cargo`/device/network run — all "pass" figures below are **self-reported, unverified by this audit**.

## Key findings

### Critical divergences / stale instructions
1. **Source doc contradicting a later correction is not fixed.** `docs/research/alternate-driver-support/02-cuda-path-compatibility.md:20-21` still asserts a 13-only NVRTC "is not [found]". Item 31 supersedes it (engine now parses `libnvrtc.so.<any N>`, unit test asserts `.so.13`), but that file is **byte-identical to HEAD** — the correction exists only inside `docs/research/driver-matrix.md`. Obsolete instruction; reconcile at source.
2. **IQ decoders are unreachable from the GGUF reader.** Items 33a/33b/33c deliberately deferred `Kind::from_tag` acceptance for tags 17 (IQ2_XS), 19 (IQ1_S), 29 (IQ1_M) because `Kind::geometry()` would need `(256,{74,50,56})` rather than the `(64,36)` fallback. Confirmed on `gh/queue-wave2:src/gguf.rs`: `from_tag` accepts `0,8,12,13,14,30,40,42` only (Q2_0/tag 42 wired by 33d, out of this bucket). Product impact: block math is proven but no IQ pack can pass index validation; items 34–37 cannot consume IQ packs yet.
3. **Perpetual queue head.** Item 16 is never ticked; every log 22→33c re-justifies skipping it as owner-gated/NOT_RUN. Harmless per-log, but it re-litigates the same decision 13× and hides true queue position. Recommend marking 16 owner-blocked/deferred in the queue.
4. **Plan-note arithmetic error:** `iq2xs_grid` is 4 KiB (512×8 B), not the "2 KiB" in the item-21 plan (item 33a records the correction).

### Pre-existing / recorded deviations
- `bash scripts/check-local.sh` is **red** on this line: clippy `needless_range_loop` at `src/strata_native_index/gqa.rs:148`; `ci.yml` and item logs run with `-A clippy::needless_range_loop`. Follow-up owed (rewrite `gqa.rs:148`, drop suppression). (item 26)
- Item 24 oracle used torch **2.9.0+cpu** vs `docs/smollm2.md` pin **2.8.0+cpu** (transformers 4.57.6 matched). Recorded, not hidden; ID match held. Pin reconciliation owed.
- Item 31: `.runner.lock` written **after** the gate block, not at step 1 — self-declared process deviation.
- Item 26: `drift-scan.yml` deliberately excluded; OpenSpec pinned **1.13.0** (not 1.14.3).

### Evidence not to lose
- Pinned refs: llama.cpp **`1deefcca3`** (`b10488-11-g1deefcca3`); nvdriver **`1980a8461009…`** (`1980a84`).
- Table FNV-1a64: `iq2xs_grid` `0xc9b1ee61e79909bd` (4096 B), `ksigns_iq2xs` `0xf19ba8f8c3292ba5` (128 B), `kmask_iq2xs` `0x0af7003a53c25e16` (8 B), `iq1s_grid` `0x6703ed863501ae2e` (16384 B).
- Block geometry (QK_K 256): Q4_K **144 B**, IQ2_XS **74 B**, IQ1_S **50 B**, IQ1_M **56 B**.
- Fleet-wide ceiling: **r580 = PTX ISA 9.0**, so CUDA 13.1+ toolkits are out of bounds on every host regardless of kernel driver — matches [workstation]'s 13.1.1 reject / 12.4 accept.
- Item 27 host: only GP102 `[pci-id-0]` + GP104 `[pci-id-1]` (**Pascal**); all Ada/GB20x rows are from the pinned tree, never re-measured.
- Item 28: [workstation] resolves but SSH banner-times-out; runbook ships commands + **empty** record table.
- Item 22 SmolLM2 bank-ceiling: budget 0.02 → `budget_met=false` (layer 0 decides; 8-bit ratio 0.2601 vs exact 15.81; layers 1–29 <0.0175); non-monotone in width.
- Item 24 bench (warm cache, CPU): B=1 137.5 ms → B=16 432.9 ms; peak RSS ~808–809 MiB; samples only (fresh-process spread ≤5.8%).

### Product implications
- CPU decode stack (Q4_K + IQ2_XS/IQ1_S/IQ1_M, Q2_0 in 33d) is now bit-exact vs GGML for block math, but **zero real-weight rows** and **no tag acceptance for IQ codes** → not usable end-to-end.
- Dense-target measurement is **NOT_RUN**: both target packs (Muse-Glimmer-1.5-30B, Qwen3.8-27B) absent; no weight download permitted. Any "2026 vs top engines" comparison from this branch has **no target-side numbers** — only SmolLM2-135M CPU figures.
- nvdriver lane is fully scaffolded and guarded (manual-only, no-install assertion, fail-closed preflight, policy tests) but **never executed** on a target host; Ada/GB20x open questions (attr 115, primary-context) remain with a named owner probe.
- CI lane is unproven: no `gpu-nvdriver` runner, `main` has no `.github/` tree (dispatch unavailable), no host boots `nvidia_rs`, all DevGate scanners NOT_RUN, and the strict-validate negative control is absent (green `specs.yml` proves well-formed, not refusal).

### Approvals
No log asserts owner approval. All device/weight/firmware steps are explicitly NOT_RUN; item 16 stays owner-gated and unticked. No implicit approval is assumed anywhere in this bucket.

## Manifest (one row per unique doc)

| Doc | Status | Note |
| --- | --- | --- |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-22.md` | done (CPU), targets NOT_RUN | bank-ceiling harness; SmolLM2 only; 2 target packs absent; layer-0 sets budget; 42 suites (reported) |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-23.md` | done (CPU skeleton) | async-ring scheduler; 14 synthetic tests; pinned mem/overlap NOT_RUN; 44 suites (reported) |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-24.md` | done (CPU) | bench v2; oracle IDs first; warm-cache only; **torch 2.9.0 vs 2.8.0 pin deviation**; 43 suites |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-25.md` | wired, positive half NOT_RUN | repeat-L6 capture gate; fail-closed proven; no real capture set; 44 suites/83 tests |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-26.md` | done (workflows/docs), lane NOT_RUN | [ci-node] lane + lint; negative control absent; **pre-existing check-local.sh red (gqa.rs:148)**; openspec 1.13.0 |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-27.md` | done (docs) | nvdriver Ada/GB20x audit; 80 cites @ `1980a84`; host is Pascal-only; attr-115/primary-ctx open |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-28.md` | done (runbook), values NOT_RUN | VFIO runbook; [workstation] SSH unreachable; empty record table; inspect-only audit 0 violations |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-29.md` | done, real-host NOT_RUN | `preflight.sh` + 18 tests; dry-run pass; real mode exit 10 on stock host (correct fail-closed) |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-30.md` | done, runner NOT_RUN | `cuda-nvdriver.yml` manual-only + no-install; 7 policy tests; mutations shown to bite; 46 suites |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-31.md` | done (docs), device cells NOT_RUN | driver matrix; 67/67 cites; **lock written late (deviation)**; supersedes 02-note claim but does not edit it |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-32.md` | done (CPU) | Q4_K decode vs run GGML C ref; 768 bits exact; negative control shown; 47 suites |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-33a.md` | done (CPU) | IQ2_XS decode; 3 table hashes; tag-17 acceptance deferred; plan "2 KiB"→4 KiB fix; 48 suites |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-33b.md` | done (CPU) | IQ1_S decode; `iq1s_grid` hash x3 sources; tag-19 acceptance deferred; 49 suites/135 tests |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-33c.md` | done (CPU) | IQ1_M decode; stitched scale; 3 negative controls; tag-29 acceptance deferred; 50 suites/148 tests |

## Limitations
- **No gate re-execution** (cargo/device/network forbidden): test/suite counts and "pass" lines are self-reported; hashes and citations were not recomputed.
- Cross-checks covered only `src/gguf.rs`, the queue tick list, and the 02-note diff; other cited code/docs were not re-verified.
- Reference harnesses live outside the repo (a scratch `tmp` directory, a local nvdriver source checkout, a sibling llama.cpp checkout); reproducibility depends on host state not captured here.
- All 14 docs are branch-local (`gh/queue-wave2`), not `HEAD`; none are shipped or reviewed-merged.
