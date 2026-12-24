# Queue item 39, second pass — the build-host lane red is unchanged and is the root blocker

Why this file is not named `item-39.md`: `2026-12-24-item-39.md` (commit
`b864ba9`) already holds that item's first execution and its red gate. This is a
re-check of the same row on a later invocation, kept as a separate log so the
first record is not rewritten.

- **Item:** Wave 5 / 39, "Run the build-host lane on this line". Output:
  workflow/docs. Gate: green run recorded.
- **Picked as:** the first unchecked row in contract order that this run can
  execute. Contract order ends `… 37, 38, 39, 40`:

  | Row | State | Why not this run's pick |
  | --- | --- | --- |
  | 16 | unchecked | Device step, owner-scheduled only. Already disposed `NOT_RUN` at `9643419`; re-recording it would duplicate that record. Items 25–38 ran past it the same way. Status refreshed below. |
  | 38 | unchecked | Its gate ("all four CI checks") is downstream of this one: one of the four is the lane job that item 39 runs, and that job is red. Its log also says "do not redo this analysis". |
  | 39 | unchecked | **Pick.** It is the head of the dependency chain, so its blocker is the root blocker. |
  | 40 | ticked | — |

  H1–H6 were never candidates.
- **Outcome:** **BLOCKED, unchanged — no lane dispatch.** The red recorded on
  `51683259435` still has the same cause, and the cause needs an owner decision
  that is not an unattended run's to make. Item 39 stays **unticked**, the queue
  file is unchanged by this run, and the lane was **not** re-dispatched (a
  red gate is recorded, not retried into green).
- **Branch:** `work/queue-wave2`; `git fetch origin` + `--ff-only` pull at the
  start, already current at `b864ba9` (item 39's own log commit). No other branch
  or worktree written; `main` and `research/alternate-driver-support` untouched.
- **Lock:** `docs/qa/automated-runs/.runner.lock` was absent; created at
  `2026-12-24T17:09:52-06:00`, removed at the end of this run.
- **Scope:** `git` inspection, one inspect-only hardware probe (`lspci`, `ls
  /dev/nvidia*`, `ls /usr/lib*/libcuda.so*`), one read-only `gh run list`, one
  lint-existence probe against the local toolchain, and the gate block. No lane
  dispatch, no PR action, no source/test/workflow/`Cargo.toml`/`openspec/` edit,
  no merge or rebase, no device open, no driver install, no module load, no
  service restart, no GPU work, no download.

## Evidence that the red cannot have changed

1. **No code moved under it.** `git diff --stat 46a2fa9..HEAD -- src Cargo.toml
   .github ops scripts` is **empty**. Since the failing run's head (`46a2fa9`),
   only `docs/` changed (item 40's index, item 38's note, item 39's log). The
   lane compiles the same bytes it already rejected.
2. **The lane run population is still just that one job.** `gh run list
   --branch work/queue-wave2 --limit 5` returns a single row: `51683259435`,
   `CI`, `workflow_dispatch`, **failure**, `1m38s`, 2026-12-24T23:04:58Z. No
   later run is green, and no later run exists.
3. **The toolchain gap is still open on both sides.** Lane
   `build-host-build-host-rustilio`: rustc `1.100.1`, clippy `0.1.100`. This host: rustc
   `1.97.1 (8bab26f4f 2026-07-14)`, clippy `0.1.97 (8bab26f4f6 2026-07-14)`.
   `Cargo.toml` still declares **no** `rust-version`, so Clippy's MSRV-aware
   lints still have no floor to consult. The workflow's Clippy step
   (`.github/workflows/ci.yml:81-84`) is unchanged:
   `cargo clippy --locked --all-targets --all-features -- -D warnings -A
   clippy::needless_range_loop`.
4. **The flagged line is still there, byte for byte.** `src/quant_codecs.rs:135`
   is still `for block in blocks.chunks_exact(Q2_0_BLOCK_BYTES) {` inside
   `decode_q2_0_row` (item 33d's Q2_0 row decoder).

## Why no dispatch instead of a second red run

The item's gate is "green run recorded". A re-dispatch with identical bytes on
the same runner has one possible result, and it is not green. Spending a build-host
runner slot to reproduce a recorded red is not evidence; it is the retry the
queue rules forbid ("A red gate is recorded, not retried into green"), and the
first log already states the row becomes "a re-dispatch of the same command plus
the run ID" **once a fix lands**. No fix has landed, so the dispatch step is not
reachable yet.

The red is also **not caused by item 39** (it adds no code), so the contract's
red-gate branch applies: leave unticked, record, commit the run log only, stop.
Fixing it inside this item would be worse than stopping: every available fix is
a branch-wide policy change, listed below.

## The three owner decisions (unchanged, none applied)

Each is a code or shared-state change that affects every later item, so none
belongs to an unattended run.

1. **Pin the lane toolchain** — land `ops/ci/runner/Containerfile` plus the exact
   `rustc` match in the probe, as `work/native-gates-and-bench` does. Green then
   means one toolchain instead of whatever the image carried that day.
2. **Declare the crate floor** — add `rust-version` to `Cargo.toml` so MSRV-aware
   lints stop firing for features the crate does not require.
3. **Fix or suppress the lint** — use `as_chunks` in `decode_q2_0_row`, or add a
   documented `#[allow(clippy::chunks_exact_to_as_chunks)]` next to the existing
   precedent at `src/strata_native_index/gqa.rs:148`.

Option 3 is the smallest and the only one that turns 39 green without a runner
image change; option 1 is the only one that makes green mean one fixed
toolchain. The earlier log's reasoning stands; this run adds no fourth option.

## Item 16 status refresh (inspect-only, no device opened)

Item 16 is still the owner-scheduled device step and is still **not executable**
here: no owner confirmation, no named host, no time window — which is what
`RUNNER-CONTRACT.md:24-25` requires, and what this invocation did not carry.

One fact is worth adding to its earlier log, which could not establish the device
population. An inspect-only probe of this host (no device open, no `nvidia-smi`,
no module load, no CUDA context) shows:

| Probe | Result |
| --- | --- |
| `lspci -nn` | `01:00.0` NVIDIA GP102 [GeForce GTX 1080 Ti] `[10de:1b06]`; `03:00.0` NVIDIA GP104 [GeForce GTX 1080] `[10de:1b80]`, plus their HDMI audio functions |
| `/dev` | `nvidia0`, `nvidia1`, `nvidiactl`, `nvidia-modeset`, `nvidia-uvm`, `nvidia-uvm-tools`, `nvidia-caps/*` all present |
| libcuda | `libcuda.so.580.196.11` under `/usr/lib64` and `/usr/lib` |

So item 16's blocker is **confirmation, not missing hardware**: two Pascal cards
are enumerated on this host. What the matrix still needs is the owner's
`check-cuda` run per ordinal — the selector opens a context and loads kernels
(`src/cuda.rs:40-81`), which is device work regardless of how available the cards
are. No identity, capability, driver or toolkit value is claimed for either card
by this run; the `sm_6.1` architecture of GP102/GP104 is vendor documentation,
not a selector result, and is deliberately left out of the matrix.

## Queue state after this run, and a recommendation

Waves 1–4 are ticked except 16. Wave 5 has 38 and 39 open. All three remaining
rows are owner-gated:

| Row | Gate | Blocker class |
| --- | --- | --- |
| 16 | `check-cuda` | Owner confirmation + device work |
| 39 | green lane run | Toolchain/lint policy decision (three options above) |
| 38 | all four CI checks | Downstream of 39; plus a merge of six conflict paths |

**No row in Waves 2–5 is executable by this automation as the branch stands.** A
later invocation will therefore reach the same stop, and repeating this log every
45 minutes adds no evidence. Recommended, owner-side, cheapest first:

1. Decide item 39's fix (option 3 is a one-attribute change plus a re-dispatch),
   then let one run tick 39 and re-dispatch the lane.
2. Mark 16 as owner-gated in the queue the way H1–H6 are, so automation stops
   treating it as a candidate row.
3. Only then run 38's merge as its own unit of work.

The queue file is deliberately unchanged: moving a row to a non-candidate state
is a queue-policy edit, and the contract only authorises this automation to tick
a completed row.

## Gates

Local block, run on `b864ba9` with one markdown log added (tree otherwise
identical to the last green local run):

- `cargo fmt --all -- --check`: **pass** (exit 0).
- `cargo test --locked`: **pass** — 193 passed, 0 failed, 55 test binaries.
- `cargo test --locked --all-features`: **pass** — 305 passed, 0 failed, 106
  ignored, 55 test binaries; the device-facing tests stay `ignored`.
- `cargo clippy --locked --all-targets --all-features -- -D warnings
  -A clippy::needless_range_loop`: **pass** (exit 0) under clippy `0.1.97`.
- `cargo build --locked --release --all-features`: **pass** (exit 0).
- `openspec validate --all --strict`: **pass** — 41 passed, 0 failed (41 items),
  CLI `1.13.0`.

The two test counts are identical to items 37, 38 and 39's first pass, which is
what this run should show: it adds one markdown file.
- **Item gate "green run recorded": RED (unchanged).** Run `51683259435`,
  failure at Clippy; not re-run, not claimed green.
- DevGate scanners: **NOT_RUN** — `.devgate/` is absent on this branch, as the
  queue rules allow.
- Lint-existence probe: **the lint does not exist on this host's Clippy.**
  `cargo clippy --locked --lib -- -W clippy::chunks_exact_to_as_chunks` →
  `warning[E0602]: unknown lint: clippy::chunks_exact_to_as_chunks`. Exit 0. This
  is the local half of the diagnosis: clippy `0.1.97` cannot even name the lint
  that fails the lane, so no local gate can be made to reproduce that red without
  the lane's toolchain. The same probe also re-emitted `loop variable 'sub' is
  used to index 'scales'` (`needless_range_loop`) only because it deliberately
  omitted the queue recipe's `-A` suppression; the gate block above applies it and
  is green.

## Not claimed

- No green lane result, no new run ID, no "all four CI checks" result for
  `work/queue-wave2`.
- No fix attempted: `src/quant_codecs.rs`, `Cargo.toml`, the workflows and
  `docs/ci.md` are byte-identical to `b864ba9`.
- No device opened, no `check-cuda`, no module load, no driver install, no
  service restart, no CUDA context, no weight download.
- No PR retarget, comment or open; no merge, rebase or cherry-pick; `main` and
  `research/alternate-driver-support` untouched.
- Item 16 is not ticked and no matrix cell is filled.
