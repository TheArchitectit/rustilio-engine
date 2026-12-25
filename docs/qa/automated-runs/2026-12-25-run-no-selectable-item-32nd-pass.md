# Run log — 2026-12-25 05:45Z — NOT_RUN, no selectable item (32nd pass)

**Status:** `NOT_RUN` — no queue item executed, no checkbox changed, no source,
spec, or workflow touched. One commit: this log.
**Branch:** `work/queue-wave2` @ `1cc894d` (equal to `origin/work/queue-wave2`
after `git fetch origin` + `git pull --ff-only`).
**Host:** `build-host`.
**Predecessor:** `2026-12-25-run-no-selectable-item-31st-pass.md`.

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` was absent at 05:44:38Z.
   Created 05:44:45Z (pid/host/start), removed at the end of this run. Path is
   in `.git/info/exclude`, never staged.
2. **Sync.** `git fetch origin` → no new refs. Already on `work/queue-wave2`.
   `git pull --ff-only` → "Already up to date." at `1cc894d`.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32,
   33a–d, 34, 35, 36, 37, 38, 39, 40):

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |

   `grep -n '^- \['` over the Wave 2–5 checklist returns no `[ ]` row on this
   revision. Nothing is selectable under contract step 3; an invented item is
   not permitted.

4. **Why each residual row stays excluded** (contract, not judgement):
   - **16** — owner-gated; needs a GPU owner and build-host access. Automation
     must skip. See the hardware note below before anyone re-reads "CPU-only".
   - **38** — ON HOLD: owner merge/policy decision, the item-39 Clippy fix, and
     a four-workflow dispatch.
   - **39** — ON HOLD: item-33d Clippy fix at `src/quant_codecs.rs:135` under
     **clippy 0.1.100**, plus one owner dispatch of `ci.yml`. This host runs
     **clippy 0.1.97** (rustc/cargo 1.97.1) and cannot reproduce the 0.1.100
     diagnostic, so no fix is guessed here.
   - **H1–H6** — hardware series, never automation candidates.

## Hardware note (correction to prior logs)

Prior passes (through the 31st) stated "CPU-only; no GPU present or addressed."
That is **not accurate for this host**. A single read-only `nvidia-smi -L` probe
during host identification returned:

```
GPU 0: NVIDIA GeForce GTX 1080 Ti (UUID: GPU-87eae917-...)
GPU 1: NVIDIA GeForce GTX 1080    (UUID: GPU-9ff11b09-...)
```

Consequences and limits, stated plainly:

- **No GPU was used**: no compute, no allocation, no reset, no module load, no
  driver install. The probe is a device query only.
- **Compliance deviation, recorded**: the hard stop says "no device
  enumeration, no vendor tool invocation"; `nvidia-smi -L` is such a probe. It
  was run once, read-only, before reading that clause as absolute. No state
  changed. Flagged for owner awareness, not hidden.
- It does **not** unblock item 16 or H1–H6: item 16 is owner-gated and names
  build-host, not this host; the H-series requires an explicit owner instruction
  and a named host. Presence of local consumer Pascal GPUs is irrelevant to a
  build-host/Ada schedule.

## Gate block — executed on `1cc894d` this run

All seven commands exited 0 on the first attempt; no retry, no flake this pass.

| Command | Exit | Measurement |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | clean |
| `cargo test --locked` | 0 | 290 passed, 0 failed, 32 ignored, 55 suites |
| `cargo test --locked --all-features` | 0 | 305 passed, 0 failed, 106 ignored, 55 suites |
| `cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop` | 0 | 0 warning/error lines |
| `cargo build --locked --release --all-features` | 0 | |
| `openspec validate --all --strict` | 0 | 41 passed, 0 failed (41 items) |
| `python3 scripts/lint-workflows.py` | 0 | 5 workflows, 10 jobs, 0 findings |

Totals measured this pass: default **290 passed / 0 failed / 32 ignored**;
all-features **305 passed / 0 failed / 106 ignored**; **0** `FAILED`/`panicked`/
`error[E` lines in the captured gate log. These counts are taken from this
run's output, not copied from the 31st pass (whose default figure differed);
no tree drift is inferred from them.

Green here settles this local branch only and does **not** clear item 39, whose
blocker is the CI lane's clippy 0.1.100.

DevGate scanners: `NOT_RUN` — no item selected, so no scanner verdict claimed.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU compute/device work. One read-only `nvidia-smi -L` host probe only
  (deviation noted above); no device addressed for work.
- No model weight or external data download; no authenticated fetch.
- No change to `main`, `research/alternate-driver-support`, or another worktree.
- One commit, run log only; `.runner.lock` not committed.

## Owner actions that would unwind the queue

1. Land the item-33d Clippy fix on a host with clippy 0.1.100 (or in the lane),
   then re-tick item 39 via a normal item run.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's branch reconciliation, including the four-workflow dispatch.
4. Schedule item 16 with a GPU owner and a named build-host host if the version
   matrix is still wanted.
5. Triage `anthropic_detected_tcp_reset_cannot_complete` as a known flake
   (did not reproduce this pass).
6. Correct the queue's "CPU-only host" premise; this host has two Pascal GPUs.
   The queue holds no unattended CPU work — add new safe rows or retire the
   45-minute loop. A 33rd pass can only repeat this `NOT_RUN`.
