# Run log — 2026-12-25 05:34Z — NOT_RUN, no selectable item (30th pass)

**Status:** `NOT_RUN` — no queue item executed, no checkbox changed, no source,
spec, or workflow touched. One commit: this log.
**Branch:** `work/queue-wave2` @ `933118f` (equal to `origin/work/queue-wave2`
after `git fetch origin` + `git pull --ff-only`).
**Host:** `cachyos-plasma`, CPU-only; no GPU present or addressed.
**Predecessor:** `2026-12-25-run-no-selectable-item-29th-pass.md` (gated on
`6527b32`; `933118f` adds only that log file).

## Contract steps performed

1. **Lock.** `docs/qa/automated-runs/.runner.lock` was absent at 23:34:37 local
   (05:34Z). Created for this run (session `ses_aut_2a9d01899001n3sJeoPEtVpP0n_105`,
   host `cachyos-plasma`) and removed at the end. Never staged or committed.
2. **Sync.** `git fetch origin` → no new refs. Already on `work/queue-wave2`.
   `git pull --ff-only` → "Already up to date." at `933118f`.
3. **Selection.** Scanned `openspec/AUTOMATED-RUN-QUEUE.md` in the contract order
   (20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a–d,
   34, 35, 36, 37, 38, 39, 40):

   | State | Count | Rows |
   | --- | --- | --- |
   | ticked `[x]` | 26 | 20, 19, 21, 17, 18, 22, 24, 23, 15, 25, 26, 27, 28, 29, 30, 31, 32, 33a, 33b, 33c, 33d, 34, 35, 36, 37, 40 |
   | unchecked `[ ]` | **0** | — |
   | ON HOLD `[~]` | 3 | 16, 38, 39 |

   `grep -n '\- \[ \]'` over the Wave 2–5 range returns no matches on this
   revision. Nothing is selectable under contract step 3, and an invented item
   is not permitted.

4. **Why each residual row is excluded** (by the contract, not by judgement):
   - **16** — owner-gated CUDA device description/version matrix; needs a GPU
     owner and dell-u2 access. Automation must skip.
   - **38** — ON HOLD: owner merge/policy decision plus the item-39 Clippy fix
     and a four-workflow dispatch.
   - **39** — ON HOLD: needs the item-33d Clippy fix at
     `src/quant_codecs.rs:135` under **clippy 0.1.100**, plus one owner dispatch
     of `ci.yml`. Local toolchain is clippy **0.1.97** (rustc/cargo 1.97.1), so
     this host cannot reproduce the 0.1.100 diagnostic and must not guess at a fix.
   - **H1–H6** — hardware series, never automation candidates.

## Gate block — executed on `933118f` this run

| Command | Exit | Note |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | |
| `cargo test --locked` | 0 | 193 passed, 0 failed, 0 ignored, 55 suites |
| `cargo test --locked --all-features` | **101 → 0** | attempt 1 red on one flake; attempt 2 green — see below |
| `cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop` | 0 | 0 warning/error lines |
| `cargo build --locked --release --all-features` | 0 | |
| `openspec validate --all --strict` | 0 | 41 passed, 0 failed (41 items) |
| `python3 scripts/lint-workflows.py` | 0 | 5 workflows, 10 jobs, 0 findings |

### One red attempt, characterized as a pre-existing flake

Attempt 1 of `cargo test --locked --all-features` failed:

```
test anthropic_detected_tcp_reset_cannot_complete ... FAILED
thread 'anthropic_detected_tcp_reset_cannot_complete' panicked at
  tests/local_chat_api.rs:317:9: no further decode after observed reset
test result: FAILED. 9 passed; 1 failed; 2 ignored
error: test failed, to rerun pass `--test local_chat_api`
```

Evidence that this is not item-caused and not a real regression:

- No item was executed, so no queue change exists to have caused it. `933118f`
  differs from the previously gated `6527b32` only by the 29th-pass run log
  (verified with `git diff --name-only 6527b32 933118f`).
- The test passes **5/5** in isolation on this tree
  (`cargo test --all-features --test local_chat_api anthropic_detected_tcp_reset_cannot_complete`).
- A full second run of `cargo test --locked --all-features` is **green**:
  305 passed, 0 failed, 106 ignored, 55 suites. No `FAILED` line.
- The loopback fixtures bind ephemeral ports (`LoopbackChat::bind(0)`), so this
  is not a fixed-port collision. The failure is a load-sensitive timing
  assertion: `LiveSession::decode` blocks on a 12 s client gate and the
  reset-detection path, so under full-suite parallelism the client can observe
  the reset and still trigger a follow-up decode (line 317).
- Aggregate across the green runs: **498 passed, 0 failed, 106 ignored** —
  identical to the 29th pass, i.e. no tree drift.

Recorded, not retried into green: the red attempt is logged above rather than
suppressed. Green here settles this local branch only and does **not** clear
item 39, whose blocker is the CI lane's clippy 0.1.100.

DevGate scanners: `NOT_RUN` — no item was selected, so no scanner verdict is
claimed.

## Hard-stop compliance

- No driver install, module load, service restart, or device reset.
- No GPU work, no device enumeration, no vendor tool invocation.
- No model weight or external data download; no authenticated fetch.
- No change to `main`, `research/alternate-driver-support`, or another worktree.
- One commit, run log only; `.runner.lock` not committed.

## Owner actions that would unwind the queue

1. Land the item-33d Clippy fix on a host with clippy 0.1.100 (or in the lane),
   then re-tick item 39 through a normal item run.
2. Dispatch `ci.yml` once and record the green run for item 39.
3. Decide item 38's branch reconciliation, including the four-workflow dispatch.
4. Schedule item 16 with a GPU owner and a named host if the version matrix is
   still wanted.
5. Triage `anthropic_detected_tcp_reset_cannot_complete` as a known flake —
   either mark it ignored/`#[serial]`, widen the gate, or fix the reset
   observation ordering — so future passes do not pay a full red-and-retry cycle.
6. The queue holds no unattended CPU work. Add new safe rows for another batch,
   or retire this 45-minute loop — a 31st pass can only repeat this `NOT_RUN`.
