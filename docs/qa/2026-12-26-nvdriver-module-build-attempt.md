# nvdriver module build attempt — 2026-12-26 (dev host)

Attempt to build the `nvidia_rs.ko` module from the nvdriver source clone so the
nvdriver lane can be exercised on this cell under the supervised driver
bring-up window (`openspec/changes/device-parity-window-2026-12-26`, owner
direction 2026-12-26: hardware test runs and benchmarks including nvdriver are
part of the delivery process). Result: the module **builds green on the latest
stable Rust toolchain (1.101.0)**; the toolchain the nvdriver clone pins
(1.100.0, with 1.100.1 equally fatal) dies inside the compiler on this crate.
This note records what ran and what it showed.

No board identity, hostname, personal absolute path or other fingerprint is in
this note (D-REV-1). The raw attempt logs, the ICE report and the gdb session
stay on this host outside the tree (most recent install log naming the module
path is `/tmp/nvdriver-install2-20261226.log`; earlier files the same way); the
run-start identity, attempts and measured results are in the gitignored
internal window record, not here.

Evidence classes, one class per claim: the attempt table rows and the build
exit lines are `measured` (what the commands printed); the root-cause reading
is `inspected` (gdb) over the measured reproduction; the superseded
host-instability reading was `inferred` and is withdrawn below; the
source-identity bullets are `inspected` (git and the hash pass); the
build-toolchain deviation is `inspected` (the recorded commands); the
bring-up-window results summarized in the standing-consequence section are
`measured` (they live in `docs/BENCH.md` and the gitignored window record, not
in this note).

## Source identity

- The dedicated clone (kept outside this repository) fast-forwarded 128
  commits to the live tip `47c14d466d0efdc86b2563f54b68635e00ce3f58`
  (branch `master`); no tracked-file edit was made.
- Source integrity before the fast-forward: `git hash-object --stdin` against
  the index blob for all 8,723 tracked files at that checkout — 0 mismatches.
  The fast-forwarded tip `47c14d46` has 8,731 tracked files; the hash pass
  covered the start-of-task identity, not the tip, and is not quoted as a tip
  integrity claim.

## What ran

All from the clone root; the build target is the repo's top-level `make
modules` (the earlier `make -C kernel-open modules` variant has no such rule).
Toolchain is the repo pin from `rust-toolchain.toml` (1.100.0, target
`x86_64-unknown-none`) unless the row says otherwise.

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
| 9 | `cargo check -p nv-rs-core` on rustc 1.100.0, under gdb | SIGSEGV at `mov (%r15),%ebx` with `r15=0x4` in the MIR dominators computation |
| 10 | `cargo check -p nv-rs-core`, `RUSTUP_TOOLCHAIN=stable` (rustc 1.101.0 / 2026-12-22) | **clean, 8.84 s** |
| 11 | `RUSTUP_TOOLCHAIN=stable make -j2 modules` | **BUILD EXIT: 0** — `nvidia_rs.ko` and three sibling modules produced; the module gate (`tools/check_kernel_module.py`) passed every check (largest stack 1008 B, no unresolved symbols) |

## Root cause: a rustc bug, not the host

Row 9 caught the fault in the act: deterministic SIGSEGV (12/12 reproductions
across the variant battery) inside
`rustc_data_structures::graph::dominators::Dominators<BasicBlock>` while the
`ctfe_limit::CtfeLimit` MIR pass evaluates `mir_for_ctfe`; `r15=0x4` is the
dangling data pointer of an empty `Vec<u32>` dereferenced at an
emptiness-unchecked slice index. The reads were also ruled out as memory:
`cargo check` (metadata-only, no codegen) reproduces, an 8 GiB four-worker
memory pattern probe found 0 bad pages, and no tracked file in the clone was
edited (the working tree's tracked sources were unmodified through the build).
1.97.1 cannot be used to sidestep it (the crates declare
`rust-version = "1.100"`), and 1.100.1 fails the same crate inside analysis.
rustc 1.101.0 compiles the crate clean (row 10) and the module green (row 11).

This supersedes the first reading of this note, which attributed the crashes to
this host's ambient SIGSEGV class; that class exists in the kernel log for
unrelated processes but is not what killed rustc here. The `2025-12-25..26`
range first written for that class was a year typo — the observed window is
`2026-12-25..26`.

## Build-toolchain deviation (recorded, deliberate)

The repo pins 1.100.0; the build used the latest stable Rust (1.101.0,
`4fe83d837 2026-12-22`) via `RUSTUP_TOOLCHAIN`, on the owner direction "lets go
to latest stable". This is a build-toolchain deviation for this window, not a
source change: no tracked source file in the clone was edited (the build
tooling rewrote its own generated `reports/` JSON outputs, restored after the
window), and the clone's pin is untouched.

## Standing consequence

- The nvdriver module builds on this host, and the supervised bring-up window
  run after this note's first version took the GPU over with it: three
  `check-cuda 0` runs exited 0 with `driver=nvdriver (proc_version)` and every
  fixture delta zero (recorded in `docs/BENCH.md`). The installer needed
  `GSP_RM_OBJECT` from an open kernel object for the Ada GSP boot ucode; the
  proprietary object lacks the `kgspBinArchive*` symbols.
- The lane rows stay `PARTIAL` until a green run on the pre-provisioned CI
  host (`openspec/changes/nvdriver-cell-provisioning`); this dev-cell evidence
  does not deliver the lane.
