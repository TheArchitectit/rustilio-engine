# Run log — 2026-12-25 03:00Z — NOT_RUN, no selectable item (third pass)

**Status:** `NOT_RUN` — nothing executed, nothing ticked, no queue row changed,
no source/spec/workflow touched. One commit: this log.
**Branch:** `work/queue-wave2` @ `1a4f4cc` (equal to `origin/work/queue-wave2`).
**Host:** `build-host`, CPU-only; no GPU addressed.
**Predecessors:** `2026-12-25-run-queue-exhausted.md` (02:39Z),
`2026-12-25-run-no-eligible-item-and-gate-baseline.md` (02:54Z).

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` absent at 02:59:39Z; created
   for this run, removed at the end. Never staged or committed.
2. **Sync.** `git fetch origin` → no new refs. `git switch work/queue-wave2` →
   already on it, up to date with origin. `git pull --ff-only` → "Already up to
   date." Clean tree except the lock.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40).

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |

   `grep '\[ \]'` over queue lines 30–119 returns zero rows. Nothing is
   selectable under the contract, so the run ends here by rule 6/"clean stop".

## New check this pass: are the ticked rows real?

Previous passes took the checkboxes at face value. This pass spot-checked that
each ticked row's named output actually exists on the tip, so "exhausted" means
*written*, not merely *ticked*:

| Item | Expected output | Present |
| --- | --- | --- |
| 15 | `docs/qa/2026-12-24-nvrtc-candidates.md` | yes |
| 17 | `src/smollm2/speculative.rs` | yes |
| 18 | `src/smollm2/batch.rs`, `docs/qa/2026-12-24-smollm2-batching.md` | yes |
| 19 | `docs/research/q4k-packed-row.md`, decoder test | yes |
| 20 | `docs/research/dense-targets.md` | yes |
| 21 | `docs/research/iq-q2-decoder-plan.md` | yes |
| 22 | `src/bank_ceiling.rs` + run log | yes |
| 23 | `src/async_ring.rs` | yes |
| 24 | `docs/qa/2026-12-24-smollm2-bench-v2.md` | yes |
| 25 | repeated-L6 capture gate script | yes |
| 26 | build-host workflow on branch | yes |
| 27 | `docs/research/nvdriver-ada.md` | yes |
| 28 | `docs/research/vfio-nvdriver-runbook.md` | yes |
| 29 | `ops/ci/nvdriver-lane/{preflight.sh,Containerfile,README.md}` | yes |
| 30 | hardened workflow + policy test | yes |
| 31 | `docs/research/driver-matrix.md` | yes |
| 32 | Q4_K row proof test | yes |
| 33a–d | scalar decoder modules/tests | yes |
| 34 | `src/ffn_shard.rs` | yes |
| 35 | `src/shard_manifest.rs` | yes |
| 36 | `src/dense_text.rs` | yes |
| 37 | data-gated FFN slice test | yes |
| 40 | `docs/research/INDEX.md` | yes |

All 26 ticked rows have their deliverable on the tip. The "no selectable item"
result is therefore a property of the queue, not a bookkeeping artifact.

## Why each residual row is not selectable

- **16** — owner-gated CUDA version matrix; needs a GPU owner and build-host access.
  Contract forbids automation selecting it.
- **38** — ON HOLD: owner merge/policy decision + the item-39 Clippy fix + a
  four-workflow dispatch.
- **39** — ON HOLD: needs the `src/quant_codecs.rs:135` Clippy fix under clippy
  **0.1.100** plus one owner dispatch of `ci.yml`.

Re-verified on this tip: `decode_q2_0_row` still iterates
`blocks.chunks_exact(Q2_0_BLOCK_BYTES)` at line 135. Local clippy here is
**0.1.97** (rustc 1.97.1), so this host cannot reproduce the 0.1.100 diagnostic
and must not guess at a fix; the row stays ON HOLD.
- **H1–H6** — hardware series, never automation candidates.

`openspec/OVERNIGHT-QUEUE.md` exists but targets a different branch
(`work/openspec-overnight`), is documented as "not armed", and is not the queue
this contract names. Out of scope.

## Gate block — executed this run on the content of `1a4f4cc`

`git diff be39888..1a4f4cc` is this run log only, so the tree under test is
identical to the baseline of the 02:54Z pass.

```
cargo fmt --all -- --check                                        exit 0
cargo test --locked                                               exit 0
cargo test --locked --all-features                                exit 0
cargo clippy --locked --all-targets --all-features -- -D warnings \
  -A clippy::needless_range_loop                                  exit 0
cargo build --locked --release --all-features                     exit 0
openspec validate --all --strict                                  exit 0
```

Aggregate: **498 passed, 0 failed, 106 ignored** (193 + 305). No `FAILED` line,
no clippy diagnostics. DevGate scanners: `NOT_RUN` (`.devgate/` absent here).
Toolchain: rustc/cargo 1.97.1, clippy 0.1.97, openspec 1.13.0.

Green here settles the local branch only. It does not clear item 39: the
recorded blocker lives on the CI lane's clippy 0.1.100, which this host lacks.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU work, no device enumeration, no vendor tool invocation.
- No model weight or external data download; no authenticated fetch.
- No change to `main`, `research/alternate-driver-support`, or another worktree.
- One commit, run log only; `.runner.lock` and `.gate-logs/` excluded.

## Owner actions to unwind the queue

1. Land the item-33d Clippy fix on a host with clippy 0.1.100 (or in the lane),
   then untick→tick item 39 through a normal item run.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's branch reconciliation, including the four-workflow dispatch.
4. The queue has no unattended work left: add new safe CPU rows if another batch
   is wanted, otherwise this 45-minute loop will keep producing NOT_RUN logs.
