# Run log — 2026-12-25 04:20Z — NOT_RUN, no selectable item (seventeenth pass)

**Status:** `NOT_RUN` — no queue item executed, nothing ticked, no source, spec,
workflow, queue or config file changed. One commit: this log.
**Branch:** `work/queue-wave2` @ `ab28186` (= `origin/work/queue-wave2`; 0 ahead /
0 behind after `git pull --ff-only`; `git fetch origin` moved no ref).
**Host:** `build-host`, CPU-only. No vendor tool, driver, or device touched.
**Predecessor:** `2026-12-25-run-no-selectable-item-16th-pass.md`.

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` absent at check time
   (2026-12-24T22:19:41-06:00 / 2026-12-25T04:19:41Z). Wrote a fresh lock
   (pid 1584098 + start ISO) and removed it at the end of the run. Never staged,
   never committed (paths added explicitly; the lock is locally excluded, not
   `.gitignore`d, so the tracked tree is unchanged).
2. **Sync.** `git fetch origin` produced no ref movement. `git switch
   work/queue-wave2` → already on it; `git pull --ff-only` → already up to date.
   HEAD `ab28186` == `origin/work/queue-wave2`.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40).

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |
   | H-series | 6 | H1–H6 — never automation candidates |

   `grep -nE '^\s*-\s*\[ \]' openspec/AUTOMATED-RUN-QUEUE.md` returns **nothing**;
   `grep -nE '^\s*-\s*\[~\]'` returns lines 62, 117, 118 only.
4. **Deliverable spot-check.** Outputs of ticked rows still present:
   `docs/research/dense-targets.md`, `docs/research/nvdriver-ada.md`,
   `docs/research/vfio-nvdriver-runbook.md`, `docs/research/driver-matrix.md`,
   `docs/research/INDEX.md`, `ops/ci/nvdriver-lane/`.
5. **Gate block.** Executed fresh on `ab28186` rather than inherited (below).
   Note `7f350ba..ab28186` touches only `docs/qa/automated-runs/`, so the green
   baseline is the same one the 15th/16th passes recorded.
6. Ticked nothing; committed this log only; pushed; lock removed; stopped.

## Why each residual row is still not selectable

- **16** — owner-gated CUDA device/version matrix. The contract and the queue's
  hard rules forbid selecting it automatically, and this host is CPU-only.
  Exact blocker: no GPU owner dispatch naming `build-host` for this run.
- **38** — ON HOLD: needs an owner merge/policy decision plus a four-workflow
  dispatch. Divergence, stated one way only to avoid the perspective ambiguity in
  earlier logs: `work/queue-wave2` is **92 commits ahead of** and **0 behind** the
  local `research/alternate-driver-support` (`94789b7`, an ancestor), and **92
  ahead of / 7 behind** `origin/research/alternate-driver-support` (`1425ee1`,
  advanced 2026-12-25T03:52Z). The remote tip still carries neither
  `openspec/AUTOMATED-RUN-QUEUE.md` nor `src/quant_codecs.rs`, so this is a
  content decision, not a merge the automation may take.
- **39** — ON HOLD: needs the item-33d Clippy fix at `src/quant_codecs.rs:135`
  (`for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {` inside
  `decode_q2_0_row`) under clippy **0.1.100**, plus one owner dispatch of
  `ci.yml`.
- **H1–H6** — hardware series; each requires a per-run owner instruction naming a
  host. Not automation candidates.

Queue stop condition applies: "a clean stop is better than an invented result."
The only remaining routes would be re-running an ON HOLD row or inventing an
out-of-queue item; both are contract violations.

## State re-verified this pass

1. **Item-39 blocker unchanged.** `src/quant_codecs.rs:135` still reads
   `for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {`. Local toolchain is
   rustc/cargo **1.97.1**, clippy **0.1.97**; the recorded **0.1.100** diagnostic
   is not reproducible here and was not guessed at. Local clippy is green (below),
   which does **not** clear item 39.
2. **Manual-only hardening intact.** `.github/workflows/` is exactly `ci.yml`,
   `cuda-nvdriver.yml`, `guardrails-compliance.yml`, `secret-validation.yml`,
   `specs.yml`; `grep -c 'schedule:' ci.yml` = **0**.
3. **DevGate.** `.devgate/` exists, but the queue defines no DevGate invocation
   and its scanners are GitHub Actions only → `NOT_RUN` here (no local entrypoint
   specified, none invented). Changes no gate result.

## Gate block — executed this run on `ab28186`

```
cargo fmt --all -- --check                                        exit 0
cargo test --locked                                               exit 0
cargo test --locked --all-features                                exit 0
cargo clippy --locked --all-targets --all-features -- -D warnings \
  -A clippy::needless_range_loop                                  exit 0
cargo build --locked --release --all-features                     exit 0
openspec validate --all --strict                                  exit 0
```

Aggregate test totals: **498 passed, 0 failed, 106 ignored**; zero `FAILED`
lines; zero clippy `warning:`/`error:` lines; release build clean;
`openspec validate --all --strict` → `41 passed, 0 failed (41 items)`.
Identical to the 4th–16th pass baselines. Green settles this local branch only; it
does not clear item 38 or 39. Gate log (out of tree, not committed):
`/mnt/data/build-host/tmp/opencode/gate-logs/2026-12-25-pass17.log`.

## Owner actions to unwind the queue

1. Land the item-33d Clippy fix on `work/queue-wave2` under clippy **0.1.100**.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's reconciliation against `origin/research/alternate-driver-support`
   (7 commits there are not on this line; 92 here are not there).
4. Either schedule item 16 with the GPU owner, or add new safe CPU rows to the
   queue.

**Seventeenth consecutive NOT_RUN pass at an unchanged green baseline.** No
unattended action remains; each further invocation can only reproduce this log.
Pausing the automation until one of the four owner actions lands is the
higher-value move.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU compute, device configuration, or NVRTC/nvcc work; no vendor tool invoked.
- No model weight or external data download; no authenticated fetch.
- `main`, `research/alternate-driver-support` and the other worktrees were read
  only — no branch rewritten, no other worktree touched.
- One-item maximum honoured by executing none: one commit, this log only. The
  lock and the out-of-tree gate log are not committed.
