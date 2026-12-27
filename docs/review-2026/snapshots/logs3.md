# Partition logs3 — Wave 4/5 run logs (items 33d–39)

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

Scope: 14 unique docs, all on `gh/queue-wave2` (tip `b0d89fc`), none present on
`HEAD` (`188dfde`). Read in full except where marked sampled. Ref only; no gate
was re-run (read-only audit).

## Manifest

| Doc | Status | Note |
| --- | --- | --- |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-33d.md` | DONE, ticked | Q2_0 scalar decoder + 18-byte geometry arm + tag 42; 16 tests; 4 mutation controls. Records IQ tags 17/19/29 as an **open decision, still rejected** by the reader. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-34.md` | DONE, ticked | FFN intermediate-axis shard; gate/up bitwise 1/2/4-way, down vs FP64 (tol 5e-6, measured 2.8e-7–5.6e-7). Glimmer 78 banks ⇒ no even 4-way (20/20/19/19). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-35.md` | DONE, ticked | Closed text manifest + bind/verify; 22 malformed/7 tiling negatives; FNV-1a 64 explicitly **not** cryptographic. Uses hypothetical codec mixes over real geometry. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-36.md` | DONE, ticked | Dense text scaffold: pinned config table (Glimmer 52L/13 full/6656/19968/vocab 202048; Qwen 64L/48 delta/5120/17408/248320), raw-tokenizer and head-shape contracts. Tokenizer artifact, EOS id, context length = **NOT_RUN/invented nowhere**. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-37.md` | DONE (harness); real run NOT_RUN | Data-gated layer-0 FFN gate: manifest format, SHA-256 range pins, streamed pass, `#[ignore]` opt-in. Codec coverage only f32/q8_0/q4_k/q2_0; enumerates the real pack type inventory as the next blocker. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38.md` | BLOCKED, unticked | First pass. Correct conflict set (6 paths, add/add), 14 workflow-lint findings, openspec union 42/42. Claims dispatch unavailable — **later disproved**. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38-recheck.md` | BLOCKED, refreshed | Adds the lock-race incident (a second invocation committed `8e64142c8e390198a21db8e67c0c1085fb237e49` and deleted the live lock). Corrects first pass: `workflow_dispatch` **is** available (run `51683259435`). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38-recheck-2.md` | BLOCKED, no change | Re-measured; adds that the one-line `as_chunks` rewrite compiles on host rustc 1.97.1. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38-recheck-3.md` | BLOCKED, no change | Same disposition; no owner decision landed. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38-recheck-4.md` | BLOCKED; blocker #4 WRONG | Fifth pass re-asserts "dispatch path is still closed" — contradicted by its own cited run and by passes 2/5/6. Treat as obsolete. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38-recheck-5.md` | BLOCKED; corrections | Corrects pass 5: dispatch available (workflow IDs CI `466330961` etc.); `as_chunks` already used in `src/qwen36_operators.rs`, so the fix is mechanical, not an MSRV fork. |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-38-recheck-6.md` | BLOCKED; queue EDITED | Applies `[~] ON HOLD` to row 38 (`AUTOMATED-RUN-QUEUE.md:117`) citing item 16's precedent. Contract authority for that edit is arguable (see below). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-10.md` | RED, unticked | Reproduces the lane Clippy red locally on clippy 0.1.100 (`src/quant_codecs.rs:135`); enumerates 8 constant-chunk sites of 17; no dispatch (build inputs byte-identical). |
| `gh/queue-wave2:docs/qa/automated-runs/2026-12-24-item-39-recheck-11.md` | RED, unticked | Twelfth pass; same red; wording correction (both `(lib)` and `(lib test)` fail). Loop note. |

## Critical divergences

1. **None of this work is on `HEAD`.** `HEAD` = `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (3 commits past merge
   base `c4059b55cb74f056844e89f515a4beab4d4f2f66`); `gh/queue-wave2` = 72 commits past it. Absent on `HEAD`:
   `src/quant_codecs.rs`, `ffn_shard.rs`, `shard_manifest.rs`, `dense_text.rs`,
   `openspec/AUTOMATED-RUN-QUEUE.md`, all `docs/qa/automated-runs/`, and every
   `docs/research/*` doc these logs cite (`dense-targets.md`,
   `iq-q2-decoder-plan.md`, `INDEX.md`, `ci-driver-reconciliation.md`). Any
   sprint/openspec review that assumes Wave 3–5 landed is wrong; they are an
   unmerged side line, and item 38 (the merge) is ON HOLD.
2. **A latent red gate rides on the whole line.** At `queue-wave2` tip
   `src/quant_codecs.rs:135` is still `chunks_exact(Q2_0_BLOCK_BYTES)`, and
   `Cargo.toml` still has no `rust-version`. The lane (rustc 1.100.1 / clippy
   0.1.100) fails CI on it; the host clippy 0.1.97 cannot see the lint, so the
   local block stays green. Eight constant-chunk sites need the `as_chunks`
   rewrite: `src/quant_codecs.rs:135`, `tests/iq2_xs_decoder.rs:357`,
   `tests/support/dense_slice.rs:142,580`, `tests/q4_k_row_proof.rs:306`,
   `tests/iq1_m_decoder.rs:667`, `tests/dense_ffn_slice.rs:87`,
   `tests/iq1_s_decoder.rs:438`. Verified independently here: `as_chunks` is
   already used in `src/gguf.rs:188` and `src/qwen36_operators.rs:365-367` on
   `HEAD`, so the rewrite is not an MSRV fork.
3. **Selection loop.** At tip the only `[ ]` row is 39
   (`AUTOMATED-RUN-QUEUE.md:118`); 16 and 38 are `[~]`. Twelve passes on 39 and
   seven on 38 have ended at the same owner-side blocker, and the selection rule
   will keep offering 39. Either fix the codec/lint first, or mark 39 ON HOLD,
   or the queue must stop being run unattended.

## Obsolete or contradictory instructions

- **Dispatch availability flip-flop.** Pass 1 said unavailable; pass 2 corrected
  it to available; pass 4 re-asserted "structurally closed"; passes 5–6 restored
  the correction with evidence (run `51683259435` is a `workflow_dispatch` on
  `work/queue-wave2`; `gh workflow list` shows all four active). Only the last
  state is true; pass 4's blocker #4 and pass 1's reasoning must not be reused.
- **Queue-edit authority.** Passes 3–5 and item 39 assert "marking a row ON HOLD
  is an owner decision"; pass 6 then did it for 38. `RUNNER-CONTRACT.md` step 6
  ("commit only the run log") and step 5 ("tick a completed row and nothing
  else") point the other way. This needs one written rule, because two agents
  reading the same contract reached opposite conclusions.
- **Lock concurrency.** `RUNNER-CONTRACT.md` step 1 assumes one runner per
  worktree; a second invocation deleted the live lock and committed `8e64142c8e390198a21db8e67c0c1085fb237e49`
  into the same tree. The "younger than 2 hours → exit" rule never fired. Until
  fixed, run logs can be silently interleaved.
- **Tag coverage trap.** Items 33a–33d are ticked as "decoders", but on tip
  `src/gguf.rs:51-62` accepts only tags 0, 8, 12, 13, 14, 30, 40, 42. IQ2_XS /
  IQ1_S / IQ1_M (17/19/29), Q2_K (10), Q3_K (11) are still refused at index
  time. "Done" means the scalar decoder exists, not that a pack using it loads.

## Product implications

- The dense path is blocked on **codec and reader coverage, not kernels**.
  Item 37 lists the real layer-0 types (IQ1_M/S, IQ2_XXS/XS/S, IQ3_XXS/S, Q2_K,
  Q3_K, Q8_0, BF16, F32 for Glimmer; a similar set plus IQ4_XS for Qwen). Only
  four are wired into the slice gate; BF16 has no row decoder. Next real work is
  the `Kind` geometry + row entry point for tags 17/19/29 (the pattern item 33d
  established), then Q2_K/Q3_K/bf16, then the owner-supplied ranges + oracle +
  activation that item 37 is `NOT_RUN` on.
- The shard design has a hard constraint worth carrying forward: 256-value
  banks give Glimmer 78 and Qwen 68, so 4-way whole-bank split is impossible for
  Glimmer; sub-bank splits force two decoders over one block.
- Integrity posture is two-tier and should stay that way: manifest binding is
  FNV-1a (accident detection only); the real-data gate uses per-range SHA-256.

## Evidence not to lose

- Q2_0 layout: 18 bytes, `d` at 0, `qs` at 2, QK 64, 2.25 bpw; code map
  `00/01/10/11 → -1,0,+1,+2`; six golden blocks incl. signed-zero and subnormal
  scales; mutation results (drop `-1` ⇒ 10 failures; geometry fallback ⇒ 3).
- Item 34's tolerances and measurements (above) plus the bitwise gate/up
  invariant and its non-vacuous mutation.
- Item 35's negative matrix and item 36's pinned target table — the only pinned
  metadata for both dense targets in this partition.
- Item 37's manifest field layout (8 tab-separated lines, per-range SHA-256) and
  the fail-closed exit codes (2 = NOT_RUN, 1 = refused, 0 preflight).
- Gate totals at item 39: 193 passed default / 305 all-features / 106 ignored;
  openspec 41/41. DevGate reds: `FAIL-b6334b72` empty fix_commit (open [workstation]
  freeze), `ops/` not in size-gate scope, semantic-scan tooling failure.

## Stale / over-readable claims

- Item 37's `PASS` is on a 51.6 MB all-zero Qwen-shape pack: it proves wiring
  only, no real numbers. Do not cite it as a parity result.
- Item 36's 248,070 tokenizer inventory is a source comment, not a tested fact;
  the boundary enforces 248,320 rows.
- Item 33d's "160 tests" is superseded by the 193/305 counts of later items.
- Item 35's byte tables are hypothetical codec assignments, not pack type mixes.

## Limitations

No cargo/clippy/openspec run, no `.devgate` inspection, no network or `gh`. Gate
results are the logs' self-report; I verified commit/file existence and a few
source lines only. The eight-site fix's "green on 0.1.100" claim comes from pass
9, which is outside this partition. The pinned dense-target metadata was not
cross-checked against `docs/research/dense-targets.md` (partition key
`research`). The local working tree has uncommitted `HEAD`-side changes limited
to `.guardrails/spec-dispositions.json`, the alternate-driver docs, `tasks.md`,
and `tests/driver_lane_policy.rs` (plus untracked `scripts/nvdriver/`); `src/`
is clean and no `src/nvrtc_compat.rs` edit exists (that path is absent on HEAD,
having been split into `src/nvrtc_compat/`). None of it affects `queue-wave2`,
and none of this partition's work is on `HEAD`.
