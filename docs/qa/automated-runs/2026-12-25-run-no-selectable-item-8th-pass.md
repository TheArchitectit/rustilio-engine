# Run log — 2026-12-25 03:35Z — NOT_RUN, no selectable item (eighth pass)

**Status:** `NOT_RUN` — no item executed, nothing ticked, no queue row edited, no
source/spec/workflow touched. One commit: this log.
**Branch:** `work/queue-wave2` @ `45b7830` (= `origin/work/queue-wave2` @ `45b7830`,
0 ahead / 0 behind).
**Host:** `build-host`, CPU-only; no vendor tool touched, no GPU work.
**Predecessor:** `2026-12-25-run-no-selectable-item-7th-pass.md` (03:29Z).

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` absent at 21:34:39 local
   (03:34:39Z). A fresh lock was written atomically (`set -C`) carrying pid, host,
   ISO start and session id, and it is removed at the end of this run. It was never
   staged and never committed (the path is not in `.gitignore`, so it was excluded
   by explicit path selection at commit time).
2. **Sync.** `git fetch origin` returned one ref move and it was **not** this
   branch: `research/alternate-driver-support` advanced `80db0c9..8af7fff`.
   `git switch work/queue-wave2` → already on it. `git pull --ff-only` →
   `Already up to date.` HEAD `45b7830` equals `origin/work/queue-wave2` with
   0 ahead / 0 behind. Working tree clean apart from the lock.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in the contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40), skipping 16, 38 and 39 as owner-gated or ON HOLD.

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |
   | H-series | 6 | H1–H6, never automation candidates |

   `grep -n '^- \[ \]' openspec/AUTOMATED-RUN-QUEUE.md` returns no lines. No row is
   selectable under the contract, so this run ends by the clean-stop rule ("a clean
   stop is better than an invented result"). This is the eighth consecutive pass
   reaching that conclusion.

4. **Gate block.** Executed on `45b7830` anyway, to report a real result rather
   than inherit one (below).
5. Ticked nothing; committed the run log only; pushed; lock removed; stopped.

## Scope check — no wider selection invented

The only other queue document in the tree is `openspec/OVERNIGHT-QUEUE.md`. It is a
**different queue** on a **different branch** (`work/openspec-overnight`), explicitly
"documented, not armed", and is not referenced by `RUNNER-CONTRACT.md`. Its rows are
not Wave 2–5 rows, so none was picked. Unchecked boxes inside
`openspec/changes/*/tasks.md` are per-change acceptance tasks, not queue rows; they
are hardware/import/review gated and belong to other lines. Widening selection to
either would be inventing scope.

## Upstream movement again, and again not usable

`research/alternate-driver-support` advanced one commit this pass (`80db0c9..8af7fff`).
Verified read-only, unchanged from the seventh pass finding:

- `git merge-base 45b7830 origin/research/alternate-driver-support` = `94789b7`, the
  queue branch's documented base. The branch has since added every Wave 2–5
  deliverable; upstream went its own way.
- `origin/research/alternate-driver-support:openspec/AUTOMATED-RUN-QUEUE.md` → **absent**.
- `origin/research/alternate-driver-support:src/quant_codecs.rs` → **absent**, so no
  upstream commit can carry the item-33d Clippy fix that item 39 is blocked on.

## Why each residual row is still not selectable

- **16** — owner-gated CUDA device/version matrix; needs the GPU owner to schedule
  build-host. The contract forbids automatic selection, and this host is CPU-only.
- **38** — ON HOLD: owner merge/policy decision, plus the item-39 Clippy fix, plus a
  four-workflow dispatch.
- **39** — ON HOLD: needs the `src/quant_codecs.rs:135` Clippy fix under clippy
  **0.1.100** plus one owner dispatch of `ci.yml`.
- **H1–H6** — hardware series; an owner instruction naming a host is required per run.

## State re-verified this pass

1. **Blocker line intact.** `src/quant_codecs.rs:135` is still
   `for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {` inside `decode_q2_0_row`.
   Local toolchain is rustc **1.97.1** / clippy **0.1.97**, and the local clippy gate
   is green, so the recorded **0.1.100** diagnostic is not reproducible here and was
   not guessed at. Repairing it is item-39 work under an ON HOLD row — not batchable
   into a no-item run.
2. **Manual-only hardening intact.** `.github/workflows/` holds exactly `ci.yml`,
   `cuda-nvdriver.yml`, `guardrails-compliance.yml`, `secret-validation.yml`,
   `specs.yml`; `grep -c 'schedule:' ci.yml` = 0. Item 39 still needs one owner
   dispatch, not a code change.
3. **DevGate.** `.devgate/` is absent from the index (`git ls-files .devgate` → 0
   paths), so the DevGate scanners stay `NOT_RUN`: the queue defines no invocation
   and the checkout is not part of this branch tip.

## Gate block — executed this run on `45b7830`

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
all-features). Zero `FAILED` lines; zero clippy `warning:`/`error:` lines;
`openspec validate --all --strict` → `41 passed, 0 failed (41 items)`. DevGate
scanners: `NOT_RUN` (above). Counts are byte-identical to the 4th–7th pass baselines,
so nothing regressed since `1751a27`.

Green here settles the local branch only. It does **not** clear item 39 (blocker is on
the CI lane's clippy 0.1.100) or item 38.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU compute, no device configuration, no NVRTC/nvcc work; no vendor tool was
  invoked this pass (unlike the seventh pass, which noted one stray `nvidia-smi`).
- No model weight or external data download; no authenticated fetch.
- `main`, `research/alternate-driver-support` and other worktrees were read only.
- One item maximum honoured by executing none: one commit, run log only. The lock and
  the out-of-tree gate log (`/mnt/data/build-host/tmp/opencode/gate-logs/`) are not
  committed.

## Owner actions to unwind the queue

1. Land the item-33d Clippy fix on `work/queue-wave2` with clippy 0.1.100 (CI lane or
   a host carrying that toolchain); then item 39 can run normally.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's branch reconciliation, including the four-workflow dispatch. Note
   `research/alternate-driver-support` carries neither the queue, nor the run-log
   history, nor `src/quant_codecs.rs`, so that reconciliation is a real content
   decision, not a fast-forward.
4. Either schedule item 16 with the GPU owner or add new safe CPU rows.

Until one of those happens the 45-minute loop can only emit further NOT_RUN logs at an
unchanged green baseline. This is the eighth such log; pausing the loop is the
higher-value action. Nothing in the queue can be advanced unattended.
