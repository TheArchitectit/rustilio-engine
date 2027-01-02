# Review snapshot — `logs1` (queue-wave2 run logs, records 14–27)

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

Audited partition: key **`logs1`** of the assignment algorithm = the 14 automated-run
logs at sorted indices 14–27. All 14 are off-HEAD docs on **`gh/queue-wave2`** under
`docs/qa/automated-runs/`. HEAD = `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; branch tip at audit = `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6`
(merge-base `c4059b55cb74f056844e89f515a4beab4d4f2f66`; branch is **72 ahead / 3 behind** HEAD). None of these docs
exist on HEAD, and neither do the source outputs they describe — everything here is
**branch-only, unmerged**.

Read status: all 14 read in full via `git show`. Item-16 records are near-duplicates
(templated re-verification); their unique deltas only are reflected below. Line-number
citations were spot-checked against branch `src/` (see Divergences).

## Counts

- Unique docs audited: **14** (9 × item 16, 5 × items 17–21).
- Item 16 cluster in this slice spans records **1, 2, 4, 5, 6, 7, 8, 9, 10** of 22 total
  (records 3 and 11–22 live in `logs0`). All are `NOT_RUN`.
- Executed deliverables: **5** (items 17, 18, 19, 20, 21) — real CPU-only work with gate numbers.
- Green local gates reported in every record; **remote [ci-node] lane is RED** the whole time.

## Critical findings

1. **Item 16 is structurally un-executable by automation — the loop is the finding.**
   The item gate is "`check-cuda` only if GPU owner already scheduled it; otherwise
   NOT_RUN". The only cell producer, `check-cuda` (`src/main.rs:391` → `check_cuda`
   → `Cuda::new` → `CudaContext::new` + kernel loads + stream), opens a live device;
   `RUNNER-CONTRACT.md:24-25` allows that only with an owner-named host/window, which
   never arrived. Contract order re-selects row 16 every run while it stays `- [ ]`, so
   it stops identically. My slice's proposed fix (reclassify 16 as owner-gated like
   H1–H6) was **adopted on the branch after this slice**: at tip, `openspec/AUTOMATED-RUN-QUEUE.md`
   now reads `[~] 16 … ON self-authorized: needs owner-scheduled [workstation] access; automation must skip`.
   So this evidence already landed — do not re-litigate it.

2. **Item 39 lane-red analysis in this slice is SUPERSEDED by later branch commits.**
   My records state the [ci-node] failure (`run 51683259435`) is a `chunks_exact_to_as_chunks`
   lint at `src/quant_codecs.rs:135` from the lane's floating `rust-1.100.0` toolchain
   that host clippy `0.1.97` "cannot even name", and offer three options incl. a one-line
   `#[allow]` beside `src/strata_native_index/gqa.rs:148`. Tip commits (`b7087770acc054b50a37dfb1981955f1d5655d6b`, `afc9f910838eed41fd498da74819a133121a6121`,
   `51ed86fa9cb13289f97d3f87a15e99541a811f66`, `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6`) re-measured on **clippy 0.1.100**, **disproved the one-line fix**
   (red needs an **eight-site** change), and still left row 39 unticked. Treat the slice's
   "smallest = one-line allow" as obsolete; the eight-site fix + `0.1.100` measurement is
   the evidence to keep.

3. **Branch is 3 commits behind HEAD — item 38 is the real reconciliation gap.**
   HEAD advanced past the merge-base with: AIGGP gate overlay + size policy
   (`.guardrails/scope.json`, `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`), stream/JSON transport gates, and NVRTC-hardening
   that **deletes `src/nvrtc_compat.rs` and splits it into `src/nvrtc_compat/{mod,discovery}.rs`**
   (`5c1f20b04a830e50376c8a29a51d0baa03f57009`). The branch still carries the monolithic `src/nvrtc_compat.rs`. Consequence:
   item-16 citations to `nvrtc_compat::compile_all` point at a path that no longer exists on
   HEAD; item 38's merge is not a formality but a real 23-file/2-module move. Item 38 is
   `[~] ON self-authorized` at tip; row 39 is the only `- [ ]` left.

4. **Host-identity divergence — automation host ≠ [workstation].** The rechecks enumerate, via
   inspect-only probes, **two Pascal cards** (`[BDF-0]` the GP102 cell `[pci-id-0]`,
   `[BDF-1]` the GP104 cell `[pci-id-1]`) and `libcuda.so.580.196.11`. But the parity artefact
   they cite (`docs/qa/2026-12-24-cuda-device-parity.md`) is [workstation] / **the 16 GiB Ada product GPU / sm_89**. These are different machines. The logs correctly refuse to fill matrix
   cells from prose, but the report should record that the run host is unconfirmed and must
   not be conflated with [workstation]. Only the owner can name the host.

5. **Completed items 17–21 are real but unshipped.** Items 17 (SmolLM2 speculative verifier),
   18 (batched decode B∈{1,2,4,8,16}), 19 (Q4_K row proof), 20 (dense target metadata),
   21 (IQ*/Q2 decoder plan + scalar prototypes) all report green local gates and item gates.
   Their outputs exist **only on `gh/queue-wave2`** — `src/smollm2/speculative.rs`,
   `src/smollm2/batch.rs`, `tests/q4_k_codec.rs`, `src/quant_codecs.rs`,
   `docs/research/{q4k-packed-row,dense-targets,iq-q2-decoder-plan}.md` are all **absent on
   HEAD**. Do not describe these as shipped.

## Obsolete / stale instructions

- Slice rule "clippy `0.1.97` cannot name the lint, so 39's one-line allow is the cheapest
  unblock" — superseded (clippy `0.1.100` reproduces it; one-line fix disproved).
- Item-16 record "next run picks 16, then 26" — stale: 26 is ticked at tip; 16 is ON self-authorized; 39 is next.
- `src/main.rs:94` cite for `Cuda::new` (recheck.md) — actual branch line is ~`92`; textual
  line drift only, conclusion unaffected. Mark such citations line-approximate, not authoritative.

## Product / evidence implications not to lose

- **Open owner decision (item 20):** target 27B unresolved — `Qwen3.8-27B` (base/pack
  revisions, IQ2_XS sizes/SHA-256 recorded) vs noted alternative `Qwen3.6-27B`. Owner must pick.
- **Silent-mis-decode hazards (item 21):** `block_q2_K` order is `scales[16],qs[64],d,dmin`,
  NOT the Q4_K `d,dmin,scales,qs` order — a Q4_K-copied row reader silently mis-decodes every
  Q2_K block. Q3_K `hmask` is 32 bytes shared across both halves (selector bit walks `1..128`).
  These were caught only by Candle cross-check, not exact-value tests.
- **Item 19:** Candle does **not** reject short blocks; the GGUF index/row reader must keep
  validating exact block geometry (`18/84/110/74/50/56` bytes).
- **Items 17/18 not claimed as perf:** output-equivalence only, one 135M checkpoint, CPU, greedy;
  2 of 5 speculative cases drafted nothing. No throughput/memory claim stands.
- Local green (193/305 tests, 55 bins, openspec 41/41 at that era) is **branch-local, doc-only
  change signature** — it is not a shipped-quality gate and coexists with a red remote lane.

## Compact manifest (one row per unique doc)

| Doc | Status | Note |
| --- | --- | --- |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16.md` | NOT_RUN (rec 1) | First execution; full blocker derivation; declines empty matrix per contract :28. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck.md` | NOT_RUN (rec 2) | Re-verified selector at moved HEAD; branch-local green (193/305). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-3.md` | NOT_RUN (rec 4) | First-hand lspci/`/dev`/libcuda probes; confirms blocker = confirmation, not absence. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-4.md` | NOT_RUN (rec 5) | Code-path re-read; reiterates 39/38 unreachable; two Pascal cards. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-5.md` | NOT_RUN (rec 6) | Re-enumerates candidates (16,38,39 only); gate table green. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-6.md` | NOT_RUN (rec 7) | "Nothing moved since 031025ad2a412616517ef280401312c2d3fbc16a"; states stop is automation ceiling. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-7.md` | NOT_RUN (rec 8) | Fresh hardware probe; enumerates Pascal pair + libcuda 580.196.11. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-8.md` | NOT_RUN (rec 9) | First to cite [workstation] parity artefact; notes it lacks verbatim line + NVRTC major.minor. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-16-recheck-9.md` | NOT_RUN (rec 10) | "Loop is the finding"; writes out owner edit (16→owner-gated) — later adopted at tip. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-17.md` | COMPLETE (branch-only) | SmolLM2 speculative verifier; block verify/KV rollback/prompt lookup; output-equiv, no perf claim. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-18.md` | COMPLETE (branch-only) | Batched decode B∈{1,2,4,8,16}; exact vs sequential; no throughput claim. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-19.md` | COMPLETE (branch-only) | Q4_K row proof (11/10 low/high nibble); Candle doesn't reject short blocks. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-20.md` | COMPLETE (branch-only) | Dense target metadata; OPEN decision Qwen3.8-27B vs 3.6-27B. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-21.md` | COMPLETE (branch-only) | IQ*/Q2/Q3 decoders + plan; Q2_K block-order + Q3_K hmask hazards; Candle cross-check. |

## Limitations

- Only items 16–21 slice audited; records 3 and 11–22 of item 16 (in `logs0`) and all
  items 38/39/40 logs were **not** read here — the 39 status above is cross-checked only
  from branch commit subjects and the queue file, not from those logs.
- No code was built or run; gate numbers are quoted from the logs, not re-executed.
- Hardware claims are the docs' own; no system/device inspection performed.
- Read-only: no existing file modified; this report is the sole write.
