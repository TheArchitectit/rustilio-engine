# Run log — 2026-12-25 04:44Z — NOT_RUN, no selectable item (twenty-second pass)

**Status:** `NOT_RUN` — no queue item executed, nothing ticked, no source, spec,
workflow, queue or config file changed. One commit: this log.
**Branch:** `work/queue-wave2` @ `1137ad1` (= `origin/work/queue-wave2`; 0 ahead /
0 behind after `git pull --ff-only`).
**Host:** CPU-only (`cachyos-plasma`). No vendor tool, driver, or device touched.
**Predecessor:** `2026-12-25-run-no-selectable-item-21st-pass.md`.

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` was **absent** on entry
   (`2026-12-25T04:44:41Z`), so no staleness decision was required and no stale
   lock was removed. Wrote a fresh lock (session
   `ses_aut_2a9d01899001n3sJeoPEtVpP0n_95`, host `cachyos-plasma`, start ISO) and
   removed it at the end of the run. The path is excluded through
   `$(git rev-parse --git-common-dir)/info/exclude:7` (this worktree's `.git` is a
   gitdir file pointing at `/mnt/data/git/rustilio-engine/.git/worktrees/rustilio-driver-work`),
   confirmed by `git check-ignore -v`; it was never staged and never committed.
2. **Sync.** `git fetch origin` → no new refs, no moved tips. `git switch
   work/queue-wave2` → already on it; `git pull --ff-only` → already up to date.
   HEAD `1137ad1` == `origin/work/queue-wave2`, `git rev-list --left-right --count
   work/queue-wave2...origin/work/queue-wave2` = `0 0`.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40). Item 16 is skipped as owner-gated.

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |
   | H-series | 6 | H1–H6 — never automation candidates |

   `grep -nE '^\s*-\s*\[ \]' openspec/AUTOMATED-RUN-QUEUE.md` returns **nothing**;
   `grep -nE '\[~\]'` returns lines 62, 117, 118 only.

   H1–H6 were not considered: the contract forbids picking any H-series row.
4. **Cross-ref check for a newer queue.** Every ref that carries the file is
   exhausted, and the remaining refs carry no copy of it:

   | Ref | Queue file | Unchecked rows |
   | --- | --- | --- |
   | `origin/work/queue-wave2` | present | 0 |
   | `origin/work/openspec-automated-run` | present | 0 |
   | `origin/main` | absent | — |
   | `origin/research/alternate-driver-support` | absent | — |
   | `origin/work/native-gates-and-bench` | absent | — |
   | `origin/work/openspec-overnight` | absent | — |
   | `origin/backup/pre-alpha-f077294` | absent | — |

   No owner-side queue update is pending on any ref, so no newer row is being
   missed.
5. **Deliverable spot-check.** Outputs of every ticked row are still present:
   `docs/research/dense-targets.md`, `docs/research/nvdriver-ada.md`,
   `docs/research/vfio-nvdriver-runbook.md`, `docs/research/driver-matrix.md`,
   `docs/research/INDEX.md`, `ops/ci/nvdriver-lane/`.
6. **Gate block.** Executed fresh on `1137ad1` this run (results below), not
   inherited from the 21st pass.
7. Ticked nothing; committed this log only; pushed; lock removed; stopped.

## Why each residual row is still not selectable

- **16** — owner-gated CUDA device/version matrix. The contract, the queue hard
  rules and the row's own ON HOLD marker forbid automatic selection, and this
  host is CPU-only. Exact blocker: **no GPU owner dispatch naming `dell-u2` for
  this run**.
- **38** — ON HOLD: needs an owner merge/policy decision plus the item-39 Clippy
  fix and a four-workflow dispatch. Divergence measured this run:
  `git rev-list --left-right --count work/queue-wave2...origin/research/alternate-driver-support`
  = `97 7` (97 commits here not there — the 97th is the 21st-pass log — and 7
  there not here). The remote tip carries neither `openspec/AUTOMATED-RUN-QUEUE.md`
  nor `src/quant_codecs.rs`, so this is an owner content decision, not a merge the
  automation may take.
- **39** — ON HOLD: needs the item-33d Clippy fix at `src/quant_codecs.rs:135`
  (`for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {` in `decode_q2_0_row`)
  under clippy **0.1.100**, plus one owner dispatch of `ci.yml`. Local toolchain
  is rustc/cargo **1.97.1**, clippy **0.1.97**, openspec **1.13.0**; the recorded
  **0.1.100** diagnostic is not reproducible here (`cargo clippy --locked
  --all-targets --all-features -- -D warnings -A clippy::needless_range_loop` is
  green) and was not guessed at, so no speculative "fix" was made. Local clippy
  being green does **not** clear item 39.
- **H1–H6** — hardware series; each requires a per-run owner instruction naming a
  host. Never automation candidates.

Queue stop condition applies: "a clean stop is better than an invented result."
The only remaining routes would be re-running an ON HOLD row, taking an owner
decision, or inventing an out-of-queue item; all are contract violations. In
particular the item-33d Clippy fix was **not** applied: it is not a queue row, it
depends on an external clippy version, and applying it would be an unrequested
change to a file another item is gated on.

## Manual-only hardening re-verified

`.github/workflows/` is exactly `ci.yml`, `cuda-nvdriver.yml`,
`guardrails-compliance.yml`, `secret-validation.yml`, `specs.yml`;
`grep -c 'schedule:' .github/workflows/ci.yml` = **0**. DevGate: the queue defines
no DevGate invocation and its scanners are GitHub Actions only → `NOT_RUN` here
(no local entrypoint specified, none invented). Changes no gate result.

## Gate block — executed this run on `1137ad1`

```
cargo fmt --all -- --check                                        exit 0
cargo test --locked                                               exit 0
cargo test --locked --all-features                                exit 0
cargo clippy --locked --all-targets --all-features -- -D warnings \
  -A clippy::needless_range_loop                                  exit 0
cargo build --locked --release --all-features                     exit 0
openspec validate --all --strict                                  exit 0
```

Summing the `test result:` lines per section: **498 passed / 0 failed / 106
ignored** (110 `test result:` lines), 0 `warning`/`error` lines from clippy, and
`Totals: 41 passed, 0 failed (41 items)` from `openspec validate --all --strict`.
Identical to the baseline recorded by the 4th–21st passes.

Gate log (out of tree, not committed):
`/mnt/data/user001/tmp/opencode/gate-logs/2026-12-25-pass22.log`.

Green settles this local branch only; it does not clear item 38 or 39.

## Owner actions to unwind the queue

1. Land the item-33d Clippy fix on `work/queue-wave2` under clippy **0.1.100**.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's reconciliation against `origin/research/alternate-driver-support`
   (7 commits there are not on this line; 97 here are not there).
4. Either schedule item 16 with the GPU owner, or add new safe CPU rows to the
   queue.

**Twenty-second consecutive NOT_RUN pass at an unchanged green baseline.** No
unattended action remains; each further invocation can only reproduce this log.
Pausing the automation until one of the four owner actions lands is the
higher-value move.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU compute, device configuration, or NVRTC/nvcc work; no vendor tool
  invoked.
- No model weight or external data download; no authenticated fetch.
- `main`, `research/alternate-driver-support`, `backup/pre-alpha-f077294` and the
  other worktrees were read only — no branch rewritten, no other worktree
  touched.
- One-item maximum honoured by executing none: one commit, this log only. The
  lock and the out-of-tree gate log are not committed.
