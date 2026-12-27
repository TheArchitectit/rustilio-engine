# Snapshot: `wave` partition — `gh/queue-wave2`

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

**Verified at:** HEAD `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (2026-12-25 02:15:35 UTC).
**Source ref:** `gh/queue-wave2` tip `b0d89fc` (2026-12-24 20:15:54 -0600 = 2026-12-25 02:15 UTC).
**Merge base:** `94789b7`. HEAD is **not** an ancestor of the wave; the two lines diverged there.
**Scope:** the 14 docs assigned to key `wave` (11 exist only off-branch; 3 also exist on HEAD). Read in full; the 3 shared files were compared by diff.

## Verdict

None of this partition is shipped on HEAD. The wave branch carries the entire Wave 2–5 body of work (`docs/ci.md`, four CI workflows, `quant_codecs.rs`, the QA notes) that HEAD does not have. HEAD advanced past the merge base with one NVRTC hardening commit, so the wave's OpenSpec state for `nvrtc-generation-selection` is **older and contradictory** with HEAD, not a parallel copy. Treat the wave docs as authoritative for wave's own code and as **stale for HEAD wherever NVRTC is concerned**.

## Critical divergences

1. **OpenSpec change state is split by branch (highest risk).**
   - `gh/queue-wave2:openspec/changes/nvrtc-generation-selection/design.md:6-14` is the short pre-hardening text; `HEAD:.../design.md:6-23` is the newer hardened design (override "never re-sorted", `ld.so.cache`/`LD_LIBRARY_PATH` discovery, lazy newest-first compile, `libcuda.so.1` interposition), added by `5c1f20b04a830e50376c8a29a51d0baa03f57009`.
   - `gh/queue-wave2:.../tasks.md:3-9` is fully checked; `HEAD:.../tasks.md` has the same seven items **unchecked**. `5c1f20b04a830e50376c8a29a51d0baa03f57009` deliberately reset them while rewriting the design.
   - A merge or cherry-pick that takes the wave version either resurrects checked tasks over a rewritten design or conflicts. The wave's checked state is not evidence of HEAD completion.

2. **`docs/ci.md` operational claims are falsified by later wave evidence.**
   - `gh/queue-wave2:docs/ci.md:28-31` says "No workflow on this line has executed yet, and none can start from here"; in fact run `51683259435` (`CI`, `workflow_dispatch`, failure, 2026-12-24T23:04:58Z) ran on `work/queue-wave2` (recorded in the item-39 logs and the rechecks).
   - The same sentence, and open-decision D-05, say "`main` carries no `.github/` tree"; `main` carries an **empty** `.github` tree (`38270b5`), as the reconciliation note itself already found.

3. **`docs/ci.md` understates the known Clippy red.** `docs/ci.md:58,114,134` name only `src/strata_native_index/gqa.rs:148`. The item-39 recheck series records a second, lane-specific red at `src/quant_codecs.rs:135` and an eight-site `needless_range_loop` class under the lane's Clippy `0.1.100` (host is `0.1.97`; `Cargo.toml` has no `rust-version`). The doc treats the single suppression as sufficient; the lane result says it is not.

4. **`docs/research/INDEX.md` is factually wrong about item 39.** `INDEX.md:133` says "Item 39 has no log: it is still **OPEN**"; 12 item-39 logs exist, including the original `2026-12-24-item-39.md` that records the red run. `G-07` (`INDEX.md:187`) still says the blocker is "needs D-04 and D-10 first" (a dispatch route), but the lane was dispatched and failed; the live blocker is the red gate plus an unfixed Clippy class. By the index's own rule ("the linked file wins; this table is the thing to fix"), this row needs correction.

5. **`docs/qa/2026-12-24-nvrtc-candidates.md` is accurate for wave, obsolete on HEAD.** It describes `src/nvrtc_compat.rs` (single file, 7 tests, five hard-coded dirs) and its F3 finding (`:93-96`) that `/opt/cuda` is missed. On HEAD that file no longer exists (split to `src/nvrtc_compat/{mod,discovery}.rs` + `cuda_soname.rs`), `discovery.rs:137` scans `/opt/cuda` and loader-visible names, and the test set is different (6 tests). F1/F2 are likewise superseded by the hardened design. Keep the doc as the wave-branch record only.

## Obsolete instructions / stale pointers

- Queue item 15's deliverable path `src/nvrtc_compat.rs` (`AUTOMATED-RUN-QUEUE.md:17`) no longer exists on HEAD.
- The queue's stated base `c4059b55cb74f056844e89f515a4beab4d4f2f66` (`AUTOMATED-RUN-QUEUE.md:4`) is behind HEAD; the run recipe's `git switch work/queue-wave2` assumes a worktree that is not this one.
- `docs/ci.md` runner registration, host state, image "not on this branch yet" and 41-item OpenSpec count are point-in-time observations, not current facts; the image `ops/ci/runner/Containerfile` is absent on both refs.
- The `RUSTILIO_NVRTC` workaround in the nvrtc QA note still works but the gap it works around is closed on HEAD.

## Product implications

- **Qwen3.8-27B is not a plain transformer trunk.** `dense-targets.md:41` records 48 Gated DeltaNet linear-attention layers + 16 full-attention; "dense" there means dense FFN, not dense attention. The item-36 adapter scaffold must handle the hybrid linear-attention/SSM path, or the target cannot load even after codecs land.
- **Codec wall is the real dense blocker.** Both target packs carry `IQ*`, `Q2_K`, `Q3_K`, `IQ4_XS`; `src/gguf.rs` rejects them at index time and Candle 0.11.1 has no IQ kernels. Only `Q2_0` has been accepted so far; D-02 is open.
- **Batching evidence is CPU-only and fixed-width.** `smollm2-batching.md` / `smollm2-bench-v2.md` show exact per-session IDs and ~5× at B=16 on a 135M model, but 34–42% of KV is padding, there is no continuous batching/paging, and timings are single-host samples (process drift up to 5.8%). Do not read this as target-model or GPU throughput.
- **Oracle drift is unresolved:** local torch `2.9.0+cpu` vs pinned `2.8.0+cpu` (D-08); all load/timing numbers are warm-cache only (cold-cache `NOT_RUN`).
- **nvdriver lane is unproven.** `ops/ci/nvdriver-lane/README.md:125` states preflight has never passed on a real `nvidia_rs` host; H1–H6 device gates remain `NOT_RUN`. No lane result exists anywhere.

## Evidence not to lose

- Exact per-session ID equality gates and the "timing is reported, never asserted" rule (`smollm2-*`).
- Q4_K 144-byte block contract, ascending-column/`fmad=false` rules (`q4k-packed-row.md`), and the layout traps: Q2_K's trailing `d`/`dmin`, IQ1_M's stitched scale, Q3_K's shared `hmask` (`iq-q2-decoder-plan.md`).
- Pinned dense target identities, file SHA-256s, FFN byte/param sizes and licences (`dense-targets.md`).
- [workstation] freeze timeline and the 32,966-restart crash loop; watchdog/PDU/alert follow-ups (`2026-12-25-[workstation]-freeze.md`).
- The six-prompt bank-ceiling set (`scripts/bank-ceiling-prompts.txt`) and the index's 102 resolving links (validated: 102/102 present on the wave ref).

## No assumed approvals

D-01…D-13, G-01…G-07 and H1–H6 are all still open owner decisions or `NOT_RUN`/`BLOCKED` gates. Item 39 is unticked and its run was red. Nothing here is a green gate or an approval.

## Manifest (one row per unique doc)

| Ref:path | Status | Note |
| --- | --- | --- |
| `gh/queue-wave2:docs/ci.md` | NEW off-branch; **stale claims** | Falsified "no workflow executed / none can start" (`:28`); clippy red scope understated (`:58,114`); item-39 drift D-05 open |
| `gh/queue-wave2:docs/qa/2026-12-24-nvrtc-candidates.md` | NEW off-branch; **superseded on HEAD** | Accurate for wave's single-file selector; F3 (`/opt/cuda`) closed on HEAD; path/tests changed |
| `gh/queue-wave2:docs/qa/2026-12-24-smollm2-batching.md` | NEW off-branch; valid CPU evidence | Exact-ID gate, B∈{1,2,4,8,16}, fixed-width padding cost; no GPU/target claim |
| `gh/queue-wave2:docs/qa/2026-12-24-smollm2-bench-v2.md` | NEW off-branch; valid CPU evidence | Raw samples, VmHWM, cache caveat; torch `2.9.0` vs pinned `2.8.0` (D-08) |
| `gh/queue-wave2:docs/qa/2026-12-25-[workstation]-freeze.md` | NEW off-branch; incident record | Unattributed hard hang; no OOM/panic; 32,966 restart loop; watchdog/PDU follow-ups |
| `gh/queue-wave2:docs/research/INDEX.md` | NEW off-branch; **stale row** | 102/102 links resolve; item-39 "no log" (`:133`) and G-07 blocker (`:187`) wrong |
| `gh/queue-wave2:docs/research/dense-targets.md` | NEW off-branch; valid metadata | Pinned Glimmer 30B / Qwen3.8-27B; Qwen hybrid Gated DeltaNet (`:41`); codec blocker (`:57`) |
| `gh/queue-wave2:docs/research/iq-q2-decoder-plan.md` | NEW off-branch; valid design | Block layouts/semantics; Q2_0 done, Q2_K/Q3_K/IQ* pending; layout traps |
| `gh/queue-wave2:docs/research/q4k-packed-row.md` | NEW off-branch; design only | 144-byte block, register decode, `fmad=false`; device kernel is H4 |
| `gh/queue-wave2:openspec/AUTOMATED-RUN-QUEUE.md` | NEW off-branch; **stale base/status** | Waves 1–4 ticked; 16/38 `[~]`, 39 `[ ]`; base `c4059b55cb74f056844e89f515a4beab4d4f2f66` behind HEAD |
| `gh/queue-wave2:openspec/changes/nvrtc-generation-selection/design.md` | DIVERGED; **wave older** | Wave short text vs HEAD hardened design (`5c1f20b04a830e50376c8a29a51d0baa03f57009`) |
| `gh/queue-wave2:openspec/changes/nvrtc-generation-selection/tasks.md` | DIVERGED; **contradictory** | Wave all `[x]`, HEAD all `[ ]` (same change, same items) |
| `gh/queue-wave2:ops/ci/nvdriver-lane/README.md` | DIVERGED; **wave newer** | Wave adds preflight section (six checks); HEAD lacks it; no real-host pass (`:125`) |
| `gh/queue-wave2:scripts/bank-ceiling-prompts.txt` | NEW off-branch; input data | Six plain-completion prompts; no secrets |

## Limitations

- Read-only audit: no `cargo`, OpenSpec CLI, device, network or `.devgate` access, so the wave's stated gates were **not** re-run; statuses are copied from linked docs and spot-checked against git objects only.
- I did not audit the other partitions (`research`, `logs0..4`, `queues`, `spec-diffs`); item-39 logs were peeked only to validate claims in `docs/ci.md`/`INDEX.md`.
- Codec/decoder claims are taken from the notes; source-level bit-exactness was not re-verified.
- Point-in-time infra claims (runner registration, host state) are unverifiable here.
