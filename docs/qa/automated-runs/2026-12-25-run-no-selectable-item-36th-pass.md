# Run log — 2026-12-25 06:05Z — NOT_RUN, no selectable item (36th pass)

**Status:** `NOT_RUN` — no queue item executed, no checkbox changed, no source,
spec, or workflow touched. One commit: this log.
**Branch:** `work/queue-wave2` @ `82a2797` (equal to `origin/work/queue-wave2`
after `git fetch origin` + `git pull --ff-only`).
**Host:** `build-host` — rustc 1.97.1, cargo 1.97.1, clippy 0.1.97,
openspec 1.13.0, python 3.14.10. CPU only; no device work.
**Predecessor:** `2026-12-25-run-no-selectable-item-35th-pass.md`.

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` was **absent** at 06:04:40Z,
   so no stale lock needed clearing. Created 06:04:40Z (UTC timestamp).
   `git check-ignore -v` resolves it to
   `/mnt/data/git/rustilio-engine/.git/info/exclude:7`, so it was never staged.
   Removed at the end of this run.
2. **Sync.** `git fetch origin` → no new refs; `git switch work/queue-wave2` →
   "Already on"; `git pull --ff-only` → "Already up to date.";
   `git rev-list --left-right --count origin/work/queue-wave2...HEAD` → `0 0`.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32,
   33a–d, 34, 35, 36, 37, 38, 39, 40):

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |

   `grep -n '^\s*- \[ \]' openspec/AUTOMATED-RUN-QUEUE.md` → no matches on this
   revision. Nothing is selectable under contract step 3; inventing an item is
   not permitted, and batching is forbidden.

4. **Why each residual row stays excluded** (contract, not judgement):
   - **16** — owner-gated; needs a GPU owner and a named build-host host.
     Automation must skip.
   - **38** — ON HOLD: owner merge/policy decision, the item-39 Clippy fix, and
     a four-workflow dispatch.
   - **39** — ON HOLD: item-33d Clippy fix at `src/quant_codecs.rs:135` under
     **clippy 0.1.100**, plus one owner dispatch of `ci.yml`. This host runs
     **clippy 0.1.97**, so the 0.1.100 diagnostic cannot be reproduced or
     verified here and no fix is guessed. Inspected `src/quant_codecs.rs:130-138`:
     line 135 is the `for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES)` loop in
     `decode_q2_0_row`, which is not a `needless_range_loop` shape — the
     diagnostic most plausibly comes from the newer lint version, which argues
     against churning the code blind on a mismatched toolchain.
   - **H1–H6** — hardware series, never automation candidates.

   `openspec/OVERNIGHT-QUEUE.md` is the completed Wave 1 queue and is not a
   selection source under this contract.

   Other unchecked boxes exist under `openspec/changes/*/tasks.md`
   (`inkling2-*`, `qwen36-*`, `smollm2-cpu`, `strata-parity-baseline`). They are
   per-spec tasks, not queue rows, and every one of them requires hardware, an
   authenticated clone, RedEye/DevGate evidence, or owner review — all
   prohibited here.

## Correction to earlier logs: `.devgate/` is present, not absent

Prior passes (e.g. the 35th) recorded "`.devgate/` is absent". That premise is
stale. At repo root this run sees `.devgate/` **present** (dated 2026-12-23,
with `VERSION`, `AGENTS.md`, `CHECKSUMS.sha256`, `scripts/`, `tools/`), and it is
**gitignored** at `.gitignore:9` (`.devgate/`), hence untracked and invisible to
`git ls-files`. The working tree is otherwise clean (`git status --porcelain`
empty).

This does not change the verdict: the queue hard rule reads "DevGate scanners
are `NOT_RUN` where `.devgate/` is absent", and scanners are run *per item*.
No item ran, so scanners remain `NOT_RUN` — but the reason is now "no item
selected", not "toolchain absent". A future item-backed pass may be able to run
scanners on this host, which earlier logs wrongly assumed impossible.

## Gate block — executed on `82a2797` this run

All seven commands exited 0 on the first attempt; no retry, no flake. Captured
verbatim to `/mnt/data/build-host/tmp/opencode/.gate-36.log` (outside the repo).

| Command | Exit | Measurement |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | clean |
| `cargo test --locked` | 0 | 193 passed, 0 failed, 0 ignored, 55 suites |
| `cargo test --locked --all-features` | 0 | 305 passed, 0 failed, 106 ignored, 55 suites |
| `cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop` | 0 | 0 warning/error lines |
| `cargo build --locked --release --all-features` | 0 | finished, no warnings |
| `openspec validate --all --strict` | 0 | 41 passed, 0 failed (41 items) |
| `python3 scripts/lint-workflows.py` | 0 | 5 workflows, 10 jobs, 0 findings |

The `193/0/0` and `305/0/106` pair reproduces the 33rd, 34th and 35th passes
exactly, further confirming the 32nd pass figure as a summation error. Green
here settles this local branch only and does **not** clear item 39, whose
blocker is the CI lane's clippy 0.1.100.

**Caveat, stated rather than hidden:** `cargo clippy` and `cargo build --release`
both reported "Finished ... in 0.0Xs", i.e. they were served from warm
`target/` fingerprints because the tree is unchanged since the 35th pass. The
exit codes are real but they re-confirm a cached verdict rather than a fresh
compile. This is the same tree, so the conclusion holds; a cold rebuild was not
forced, because no item changed a byte.

DevGate scanners: `NOT_RUN` — no item selected (see correction above).

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU compute or device work; no vendor tool invoked this pass
  (`nvidia-smi` was **not** run).
- No model weight or external data download; no authenticated fetch.
- No change to `main`, `research/alternate-driver-support`, or another
  worktree's branch.
- One commit, run log only; `.runner.lock` not committed.

## Escalation — 36th consecutive empty pass

Committed queue `NOT_RUN` commits: **33** before this pass
(`git log --format=%s | grep -c 'queue: NOT_RUN'`). Log files matching
`no-selectable`: 32 before this pass; `*recheck*` logs add 42 more (21 item-16,
21 item-38). The pattern is unchanged from the 35th pass, which is itself the
point: nothing in the repo can move this queue forward, so every additional wake
produces one more near-identical file.

Owner actions, none of which automation can satisfy:

1. **Stop or gate the 45-minute automation** until new CPU rows exist. This is
   a scheduler change outside the repo and the only action that ends the waste.
2. Land the item-33d Clippy fix on a host with clippy 0.1.100 (or in the lane),
   then run item 39 normally.
3. Dispatch `ci.yml` once and record the green run for item 39.
4. Decide item 38's branch reconciliation, including the four-workflow dispatch.
5. Schedule item 16 with a GPU owner and a named build-host host, if the version
   matrix is still wanted.

Contract suggestion (repeat of the 35th pass, still unaddressed): add an
empty-queue rule — if `HEAD` is unchanged since the last `NOT_RUN` commit, skip
the gate block and append a one-line note, or exit without committing. Running a
seven-command gate to re-prove an unchanged tree is the cost of the missing rule.
