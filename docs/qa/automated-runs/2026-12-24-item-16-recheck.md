# Queue item 16, second record — still NOT_RUN, citations re-verified at `ba50b52`

Why this file is not `2026-12-24-item-16.md`: that log (commit `9643419`) already
holds item 16's first execution and its `NOT_RUN` disposition. This is the same
row reached again on a later invocation, kept as a separate file so the first
record is not rewritten. Unlike a bare repeat, this pass re-verified the
selector citations against a HEAD that has moved on (items 25–39 landed code
after `9643419`), so the "why blocked" claim is re-established at the current
bytes rather than carried forward.

- **Item:** Wave 2 / 16, "CUDA device description/version matrix from the current
  selector (one host)". Output: `docs/qa/<date>-cuda-version-matrix.md`. Gate:
  "`check-cuda` only if GPU owner already scheduled it; otherwise NOT_RUN".
- **Picked as:** the first unchecked row in contract order. The queue's
  `- [ ]` rows at pick time were:

  | Row | Contract-order position | State |
  | --- | --- | --- |
  | 16 | 10th (… 23, 15, **16**, 25, 26 …) | unchecked → **pick** |
  | 38 | 25th | unchecked |
  | 39 | 26th | unchecked |

  Every other row in Waves 2–5 is ticked. H1–H6 were never candidates: the
  contract forbids selecting them, and this run carried no owner instruction
  naming a hardware item or a host.
- **Outcome:** **NOT_RUN**. Item 16 stays **unticked**; the queue file is
  unchanged by this run. No matrix file is written (see below).
- **Branch:** `work/queue-wave2`. `git fetch origin` + `git pull --ff-only`
  reported "Already up to date" at `ba50b52`. No other branch or worktree
  written; `main` and `research/alternate-driver-support` untouched.
- **Lock:** `docs/qa/automated-runs/.runner.lock` was absent, so it was created
  at `2026-12-24T17:14:45-06:00` and removed at the end of this run.
- **Scope:** documentation only, plus the local gate block. No device was
  opened, no CUDA context, no `check-cuda`, no kernel load, no driver install,
  no module load, no service restart, no GPU work, no weight download.

## Why NOT_RUN, re-verified at `ba50b52`

The item's gate column is conditional and both halves fail: no GPU owner
scheduled this run, and the data source itself is a live device.

The only producer of matrix cells is `rustilio-engine check-cuda [device-index]`.
Traced at the current HEAD:

| Step | Location at `ba50b52` |
| --- | --- |
| Arg dispatch | `src/main.rs:391` `Some("check-cuda") if args.len() <= 2`, calls `check_cuda(ordinal)` under `#[cfg(feature = "cuda")]` |
| Command body | `src/main.rs:88` `fn check_cuda(device: usize)` → `Cuda::new(device)` at `src/main.rs:94` |
| Driver-library gate | `src/cuda.rs:45` `is_culib_present()` |
| **Context open** | `src/cuda.rs:54` `CudaContext::new(device)` |
| Identity | `src/cuda.rs:55` `ctx.name()`, `src/cuda.rs:57` `compute_capability()` |
| **Kernel load** | `src/cuda.rs:85` `load_function(symbol)` for `matvec_f32`, `relu_f32`, `add_input_f32` |
| **Stream create** | `src/cuda.rs:91` `ctx.new_stream()` |
| Emitted row | `src/cuda.rs:97-98` `"device {device}: {name}, sm_{major}{minor}, driver={summary}, nvrtc={major}.{minor}"` |
| Driver cell | `src/driver.rs:101` `summary()` = `"<kind> (<source>)"` |

`CudaContext::new` plus kernel loads plus a stream is device work by definition,
not a report. `RUNNER-CONTRACT.md:24-25` permits that only for item 16 *with*
owner confirmation; this invocation carried a generic "execute one queue item"
instruction — no named host, no schedule, no confirmation.

The alternative would be to write an all-`NOT_RUN` matrix file at
`docs/qa/<date>-cuda-version-matrix.md`. That was again declined: an empty matrix
is indistinguishable from a filled one to a later reader and would look like
evidence. The contract prefers "a clean stop … over an invented result".

## What did change since the first record

Nothing about the blocker. What this pass adds is that the citations above are
line-accurate against `ba50b52`, not against `9643419`. `git diff --stat
9643419..HEAD -- src Cargo.toml .github ops scripts` shows 15 files and 4271
insertions, so carrying the old line numbers forward would have been wrong: the
selector file itself was renumbered (`Cuda::new` moved from `:40`-adjacent
citations to the table above, `new_stream` to `:91`). The conclusion is
unchanged; the evidence is current.

The host's device population is also deliberately not re-probed by this run. The
first record and item 39's re-check log already note two Pascal cards enumerated
inspect-only. Rows are still unfilled: an inspect-only `lspci` cannot produce
`sm_{major}{minor}` as the *selector* reports it, and claiming one from vendor
documentation would be an invented cell.

## What the owner still has to supply

1. Confirm item 16 for a named host and time window (the only confirmation the
   contract accepts).
2. Run the selector once per ordinal on that host, e.g.
   `cargo run --locked --release --features cuda -- check-cuda 0`.
3. Record the emitted lines at `docs/qa/<date>-cuda-version-matrix.md`, one row
   per device, with driver kind/source and NVRTC generation per row.

## Gates

Run on `ba50b52` with one markdown log added (no code touched):

- `cargo fmt --all -- --check`: **pass** (exit 0).
- `cargo test --locked`: **pass** — 193 passed, 0 failed, 0 ignored, 55 test
  binaries.
- `cargo test --locked --all-features`: **pass** — 305 passed, 0 failed, 106
  ignored, 55 test binaries; the device-facing tests stay `ignored`.
- `cargo clippy --locked --all-targets --all-features -- -D warnings
  -A clippy::needless_range_loop`: **pass** (exit 0) under clippy `0.1.97`
  (`rustc 1.97.1`).
- `cargo build --locked --release --all-features`: **pass** (exit 0).
- `openspec validate --all --strict`: **pass** — 41 passed, 0 failed (41 items).
- **Item gate `check-cuda`: NOT_RUN** — requires device work with no owner
  confirmation; see blocker above.
- DevGate scanners: **NOT_RUN** — `.devgate/` is absent on this branch, as the
  queue rules allow.

The local block is green and the test counts match the last recorded local run
(items 37, 38, 39), which is what a documentation-only change should produce.
The branch's *remote* gate is a separate matter and stays red: the build-host lane run
`51683259435` fails at Clippy on `src/quant_codecs.rs:135`. That red is
pre-existing, is not caused by this item, and item 39's log already owns it —
this run neither re-dispatched it nor claimed anything about it.

## Not claimed

- No device identity, capability, driver or toolkit value for any host or
  ordinal; no `check-cuda` result; no matrix file, no matrix cell.
- No fix to the lane red, no lane dispatch, no new run ID, no "all four CI
  checks" result.
- No driver install, module load, service restart, device reset, CUDA context,
  GPU work or weight download.
- No queue-policy edit: item 16 remains an automation candidate row even though
  it is owner-gated, because reclassifying it is the owner's decision (item 39's
  log makes the same recommendation).
