# nvdriver module build attempt — 2026-12-26 (dev host)

Measured attempt to build the `nvidia_rs.ko` module from the nvdriver source
clone at `caa929d8` so the nvdriver lane could run on this cell. Result: **no
module produced**; the compiler dies inside the same crate under every control
knob this window could vary. This note records what ran and what it showed, so
the next window starts from facts instead of repeating it.

No board identity, hostname or other fingerprint is in this note (D-REV-1); raw
attempt logs and the ICE report stay in the gitignored window record.

## What ran

All from the clone root, pinned toolchain from `rust-toolchain.toml`
(1.100.0, target `x86_64-unknown-none`):

| # | Command variant | Result |
| --- | --- | --- |
| 1 | `make modules` | rustc interrupted by SIGILL in analysis while compiling `nv_rs_core` |
| 2 | `make modules` after cache drop | SIGSEGV, same crate |
| 3 | `drop_caches` + `RUST_MIN_STACK=64 MiB` + `make -j1` | SIGSEGV, same crate |
| 4 | host `cargo build -p nv-rs-core` (plain flags, no kernel options) | SIGSEGV, same crate |
| 5 | #4 with `CARGO_INCREMENTAL=0` | SIGSEGV, same crate |
| 6 | #5 pinned to two cores (`taskset`) | SIGSEGV, same crate |
| 7 | #5 with a 1 GiB / unlimited stack (`ulimit -s`) | SIGSEGV, same crate |
| 8 | `RUSTUP_TOOLCHAIN=1.100.1 make modules` | ICE: `index out of bounds: the len is 111135 but the index is 4294967291` at `rustc_hir_id/src/definitions.rs:254` building a `DefPath` in `check_mod_privacy` |

The kernel flag set is not the trigger (rows 4–7 use plain flags); incremental
compilation is not the trigger (row 5); core affinity is not the trigger (row 6);
the main-thread stack is not the trigger (row 7); the toolchain patch level is
not the trigger (row 8 fails inside analysis on both 1.100.0 and 1.100.1).

Source integrity was checked before concluding: `git hash-object --stdin` against
the index blob for all 8,723 tracked files — 0 mismatches, so the tree is not
corrupt on disk.

## Why this is read as host instability

The kernel log on this host records the same crash class across unrelated
processes over 2025-12-25..26 (bash, python3, an apport reporter and rustc all
SIGSEGV at unrelated addresses). The project already tracks this host's
transient-corruption class and its root-cause history (CPU auto-overclock, not
RAM; memtester's mlock silently degrades to 8 MB, so it proves nothing short).
The largest single compiler process on the box is the most exposed, and it is
this one.

## Standing consequence

- The nvdriver BENCH row stays `NOT_RUN`. The blocker is now two-stage: no
  module can be built on this host until the instability is remediated (a
  BIOS/OC/memtest action at the machine), and the lane still needs its
  pre-provisioned cell per `openspec/changes/nvdriver-cell-provisioning`.
- No nvdriver module load was attempted: with no module built there was nothing
  to load, so the proprietary driver was never unloaded and no `timeout`-wrapped
  device run under nvdriver exists to report.
