# Unattended Wave 2 runner — operating contract

**Automation:** every 45 minutes, expires 2026-12-25 morning.
**Branch:** `work/queue-wave2` in `/mnt/data/build-host/tmp/opencode/rustilio-driver-work`.

## Each run

1. Acquire `docs/qa/automated-runs/.runner.lock`. If it exists and is younger
   than 2 hours, exit with no changes. Otherwise remove the stale lock.
2. `git fetch origin && git switch work/queue-wave2 && git pull --ff-only`.
3. Pick the first unchecked item across Waves 2–5 in
   `openspec/AUTOMATED-RUN-QUEUE.md`, in numeric order (20, 19, 21, 17, 18, 22,
   24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d, 34, 35, 36, 37, 38, 39,
   40). Skip 16 (owner-gated) and any row marked ON HOLD — today 39 (needs the
   item-33d Clippy fix and one owner dispatch) and 38. Never pick an H-series
   item.
4. Execute exactly that item. Write a run log. Run the gate block.
5. Tick the checkbox, commit, push. Remove the lock. Stop.
6. On a red gate caused by the item: leave it unticked, record the failure,
   commit only the run log, remove the lock, stop.
7. On any hardware/driver/service/weight-download temptation: stop and record.

## Hard stops

- No driver install, module load, service restart, device reset, or GPU work
  unless the item is the owner-scheduled item 16 and the owner has confirmed.
- One item per run. Never batch multiple items into one commit.
- Never rewrite `main`, `research/alternate-driver-support`, or another
  worktree's branch.
- A clean stop is better than an invented result.
