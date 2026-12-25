# Run log — 2026-12-25 04:25Z — NOT_RUN, no selectable item (eighteenth pass)

**Status:** `NOT_RUN` — no queue item executed, nothing ticked, no source, spec,
workflow, queue or config file changed. One commit: this log.
**Branch:** `work/queue-wave2` @ `5ae33ac` (= `origin/work/queue-wave2`; 0 ahead /
0 behind after `git pull --ff-only`; `git fetch origin` moved no ref).
**Host:** `build-host`, CPU-only. No vendor tool, driver, or device touched.
**Predecessor:** `2026-12-25-run-no-selectable-item-17th-pass.md`.

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` absent at check time
   (2026-12-24T22:24:47-06:00 / 2026-12-25T04:24:47Z). Wrote a fresh lock
   (pid 1587262 + start ISO) and removed it at the end of the run. Never staged,
   never committed — the tracked tree is unchanged by it.
2. **Sync.** `git fetch origin` produced no ref movement. `git switch
   work/queue-wave2` → already on it; `git pull --ff-only` → already up to date.
   HEAD `5ae33ac` == `origin/work/queue-wave2`.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40).

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |
   | H-series | 6 | H1–H6 — never automation candidates |

   `grep -n "^- \[ \]" openspec/AUTOMATED-RUN-QUEUE.md` returns **nothing**;
   `grep -n "^- \[~\]"` returns lines 62, 117, 118 only.
4. **Cross-branch check for a newer queue.** Only two refs carry the queue file
   at all, and both are exhausted: `origin/work/queue-wave2` → 0 unchecked rows;
   `origin/work/openspec-automated-run` → 0 unchecked rows. `origin/main`,
   `origin/research/alternate-driver-support` and
   `origin/work/native-gates-and-bench` do not contain the file. No owner-side
   queue update is pending on any ref, so there is no newer row being missed.
5. **Deliverable spot-check.** Outputs of every ticked row still present:
   `docs/research/dense-targets.md`, `docs/research/nvdriver-ada.md`,
   `docs/research/vfio-nvdriver-runbook.md`, `docs/research/driver-matrix.md`,
   `docs/research/INDEX.md`, `ops/ci/nvdriver-lane/`.
6. **Gate block.** Executed fresh on `5ae33ac` (results below) rather than
   inherited from the 17th pass.
7. Ticked nothing; committed this log only; pushed; lock removed; stopped.

## Why each residual row is still not selectable

- **16** — owner-gated CUDA device/version matrix. The contract and the queue's
  hard rules forbid selecting it automatically, and this host is CPU-only.
  Exact blocker: no GPU owner dispatch naming `build-host` for this run.
- **38** — ON HOLD: needs an owner merge/policy decision plus a four-workflow
  dispatch. Divergence stated one way only: `work/queue-wave2` is **93 commits
  ahead of** and **7 behind** `origin/research/alternate-driver-support`
  (`7 93` from `git rev-list --left-right --count`). The remote tip carries
  neither `openspec/AUTOMATED-RUN-QUEUE.md` nor `src/quant_codecs.rs`, so this is
  a content decision, not a merge the automation may take.
- **39** — ON HOLD: needs the item-33d Clippy fix at `src/quant_codecs.rs:135`
  (`for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {` inside
  `decode_q2_0_row`) under clippy **0.1.100**, plus one owner dispatch of
  `ci.yml`. Local toolchain is rustc/cargo **1.97.1**, clippy **0.1.97**; the
  recorded **0.1.100** diagnostic is not reproducible here and was not guessed
  at, so no speculative "fix" was made. Local clippy is green, which does **not**
  clear item 39.
- **H1–H6** — hardware series; each requires a per-run owner instruction naming
  a host. Not automation candidates.

Queue stop condition applies: "a clean stop is better than an invented result."
The only remaining routes would be re-running an ON HOLD row, taking an owner
decision, or inventing an out-of-queue item; all are contract violations. In
particular the item-33d Clippy fix was **not** applied: it is not a queue row,
it depends on an external clippy version, and applying it would have been an
unrequested change to a file another item is gated on.

## Manual-only hardening re-verified

`.github/workflows/` is exactly `ci.yml`, `cuda-nvdriver.yml`,
`guardrails-compliance.yml`, `secret-validation.yml`, `specs.yml`;
`grep -c 'schedule:' .github/workflows/ci.yml` = **0**. DevGate: `.devgate/`
exists, but the queue defines no DevGate invocation and its scanners are GitHub
Actions only → `NOT_RUN` here (no local entrypoint specified, none invented).
Changes no gate result.

## Gate block — executed this run on `5ae33ac`

```
cargo fmt --all -- --check                                        exit 0
cargo test --locked                                               exit 0
cargo test --locked --all-features                                exit 0
cargo clippy --locked --all-targets --all-features -- -D warnings \
  -A clippy::needless_range_loop                                  exit 0
cargo build --locked --release --all-features                     exit 0
openspec validate --all --strict                                  exit 0
```

A sum of the `test result:` lines gives **193 passed / 0 failed** for
`cargo test --locked` and **305 passed / 0 failed / 106 ignored** for
`--all-features`: **498 passed, 0 failed, 106 ignored** in total, plus 0 warnings
or errors from clippy and `Totals: 41 passed, 0 failed (41 items)` from
`openspec validate --all --strict` — the same baseline the 4th–17th passes
recorded.

Gate log (out of tree, not committed):
`/mnt/data/build-host/tmp/opencode/gate-logs/2026-12-25-pass18.log`.

Green settles this local branch only; it does not clear item 38 or 39.

## Owner actions to unwind the queue

1. Land the item-33d Clippy fix on `work/queue-wave2` under clippy **0.1.100**.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's reconciliation against `origin/research/alternate-driver-support`
   (7 commits there are not on this line; 93 here are not there).
4. Either schedule item 16 with the GPU owner, or add new safe CPU rows to the
   queue.

**Eighteenth consecutive NOT_RUN pass at an unchanged green baseline.** No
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
