# Run log — 2026-12-25 03:04Z — NOT_RUN, no selectable item (fourth pass)

**Status:** `NOT_RUN` — nothing executed, nothing ticked, no queue row changed,
no source/spec/workflow touched. One commit: this log.
**Branch:** `work/queue-wave2` @ `1751a27` (equal to `origin/work/queue-wave2`).
**Host:** `cachyos-plasma`, CPU-only; no GPU addressed.
**Predecessors:** `2026-12-25-run-queue-exhausted.md` (02:39Z),
`2026-12-25-run-no-eligible-item-and-gate-baseline.md` (02:54Z),
`2026-12-25-run-queue-still-exhausted.md` (03:00Z).

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` absent at 03:04:43Z; created
   for this run, removed at the end. Never staged or committed.
2. **Sync.** `git fetch origin` → one non-queue ref advanced
   (`research/alternate-driver-support` `188dfde..582794f`). `git switch
   work/queue-wave2` → already on it. `git pull --ff-only` → "Already up to
   date." Clean tree except the lock.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40).

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |

   `sed -n '30,119p' … | grep '\[ \]'` returns nothing. No row is selectable
   under the contract, so the run ends by rule 6 / "clean stop". Item 16 is
   owner-gated; H1–H6 are never automation candidates.

4. **Deliverable re-check.** Every ticked row's named output still exists at
   `HEAD` (`git cat-file -e HEAD:<path>` → all 20 sampled paths present: NVRTC
   inventory, smollm2 speculative/batch + batching report, Q4_K proof, dense
   targets, IQ/Q2 plan, bank ceiling, async ring, bench v2, nvdriver Ada,
   VFIO runbook, lane preflight + Containerfile, driver matrix, FFN shard,
   shard manifest, dense text, evidence index, `src/quant_codecs.rs`).

## New facts this pass (beyond the three prior NOT_RUN logs)

1. **The item-39 blocker cannot arrive from the driver branch.** `origin/
   research/alternate-driver-support` advanced to `582794f` ("Add precommit
   review snapshots…", 9 docs files, +809 lines). That branch has *never*
   contained `src/quant_codecs.rs` — `git cat-file -e 94789b7:src/quant_codecs.rs`
   fails, and the file is absent from the branch tree. The codec file is
   queue-branch work (item 33d lineage). So the clippy-0.1.100 diagnostic at
   `src/quant_codecs.rs:135` must be fixed on the `work/queue-wave2` line; it
   will not be resolved by landing driver-branch commits.
2. **DevGate state correction.** `.devgate/` is *present* on this host as a
   gitignored local tool checkout (`.gitignore:9: .devgate/`; `git ls-files
   .devgate` is empty). Earlier logs said "absent". Scanners stay `NOT_RUN`
   regardless: the checkout is not part of the branch tip and no DevGate
   invocation is defined by this queue's gate block. Record: `NOT_RUN
   (tool checkout present but untracked; no queue-defined invocation)`.
3. **Item 30/39 policy precondition holds on the tip.** `.github/workflows/`
   contains `ci.yml`, `cuda-nvdriver.yml`, `guardrails-compliance.yml`,
   `secret-validation.yml`, `specs.yml`; `ci.yml` has `workflow_dispatch: {}`
   and no `schedule:` — the manual-only hardening is intact, so item 39 still
   needs exactly one owner dispatch, not a code change in that respect.
4. **Blocker line unchanged.** `HEAD:src/quant_codecs.rs:135` is still
   `for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {` inside
   `decode_q2_0_row`. Local clippy is **0.1.97** (rustc 1.97.1); the recorded
   diagnostic is from clippy **0.1.100**, which this host does not have, so the
   row is not reproducible here and must not be guessed at.

## Why each residual row is not selectable

- **16** — owner-gated CUDA device/version matrix; needs a GPU owner and
  dell-u2 access. Contract forbids automation selecting it.
- **38** — ON HOLD: owner merge/policy decision + the item-39 Clippy fix +
  a four-workflow dispatch.
- **39** — ON HOLD: needs the `src/quant_codecs.rs:135` Clippy fix under clippy
  0.1.100 plus one owner dispatch of `ci.yml`.
- **H1–H6** — hardware series; never automation candidates.

`openspec/OVERNIGHT-QUEUE.md` targets `work/openspec-overnight`, is documented
as not armed, and is not the queue this contract names. Out of scope.

## Gate block — executed this run on `1751a27`

```
cargo fmt --all -- --check                                        exit 0
cargo test --locked                                               exit 0
cargo test --locked --all-features                                exit 0
cargo clippy --locked --all-targets --all-features -- -D warnings \
  -A clippy::needless_range_loop                                  exit 0
cargo build --locked --release --all-features                     exit 0
openspec validate --all --strict                                  exit 0
```

Aggregate: **498 passed, 0 failed, 106 ignored** (193 default-features + 305
all-features). No `FAILED` line, no clippy diagnostics, openspec `41 passed,
0 failed`. DevGate scanners: `NOT_RUN` (see fact 2). Toolchain: rustc/cargo
1.97.1, clippy 0.1.97, openspec 1.13.0.

Green here settles the local branch only; it does not clear item 39, whose
blocker lives on the CI lane's clippy 0.1.100.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU work, no device enumeration, no vendor tool invocation.
- No model weight or external data download; no authenticated fetch.
- No modification of `main`, `research/alternate-driver-support`, or another
  worktree; only `git fetch` read that branch.
- One commit, run log only; `.runner.lock` and `.gate-logs/` excluded.

## Owner actions to unwind the queue

1. Land the item-33d Clippy fix on `work/queue-wave2` using clippy 0.1.100
   (lane or a host with that toolchain), then run item 39 through a normal
   item run.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's branch reconciliation, including the four-workflow dispatch.
4. Add new safe CPU rows if another automation batch is wanted. Waves 2–5 are
   otherwise done; this 45-minute loop will keep producing NOT_RUN logs.
