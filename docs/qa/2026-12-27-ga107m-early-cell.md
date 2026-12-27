# GA107M early-testing cell — provisioning and first measurements

**Date:** 2026-12-27
**Base commit:** `455a77aa8a50d6fcfb98fc2a518a1171797cb0a9` (public `main`, fresh clone)
**Cell class:** the GA107M early-testing cell (D-REV-1 label)
**Authorization:** O-REV-11 (early-testing GPU cell, 2026-12-27), `openspec/SPRINTS.md`
**Lane:** stock driver only
**Cell facts, measured on the cell:**
`NVIDIA GeForce RTX 3050 Ti Laptop GPU`, `4096 MiB`, `sm_86` (compute capability 8.6),
driver `620.85.02` (KMD `620.85.02`, CUDA UMD `13.5`), toolkit
`Cuda compilation tools, release 13.5, V13.5.79` (`nvcc` under `/opt/cuda`).

> Sanitized tracked record. No host name, address, serial or private path is
> reproduced; the measurements below are the exact commands and their summary
> lines, taken on the cell. Values that are board fingerprints (clock, power,
> temperature) are withheld under D-REV-1.

## Authorization and scope

O-REV-11 approves this cell as a **third cell class** — early testing — alongside
the 16 GiB Ada product-qualification cell (O-REV-9) and the Pascal GP102
research-control cell (G2, D-REV-3). Authorized here: stock-driver measurement,
fixture kernels, real-toolkit NVRTC tests, engine bring-up. Not authorized: any
driver or kernel action (no host mutation, `drv-sel-06`), any P5 qualification
claim, and any capacity or fit claim beyond this cell's own measurements. The
cells are never cross-credited (D-REV-3): nothing below is evidence for another
cell, and no other cell's result is restated as this cell's.

## Provisioning (user-level only)

The only host state added was a user-level Rust toolchain and a clone of the
public repository; no driver, kernel module, package or system file was touched.

| Fact | Value | Evidence |
| --- | --- | --- |
| `rustup` | 1.29.4 (373310ae7 2026-12-15), installed under the user's home with `--no-modify-path` | measured |
| `rustc` | 1.101.0 (4fe83d837 2026-12-22) | measured |
| `cargo` | 1.101.0 (6b5fa4792 2026-12-16) | measured |
| Toolchain selection | `rust-toolchain.toml`'s own pin: `channel = "stable"` with components `rustfmt`, `clippy`; all three installed | measured (`rustup component list --installed`) |
| `nvcc` | release 13.5, V13.5.79 (toolkit already present on the cell) | measured |
| `nvidia-smi` | driver 620.85.02, 4096 MiB, compute capability 8.6 | measured |
| Repository | fresh clone of `https://github.com/TheArchitectit/rustilio-engine.git` at the base commit | measured (`git rev-parse HEAD`) |

**Toolchain note (honest, no pin invented):** the repository's
`rust-toolchain.toml` deliberately tracks the stable channel and forbids an exact
release pin ("never pin an exact release here"). The stable toolchain resolved to
**1.101.0** at provisioning time. Older records in this tree cite 1.100.1; that
is a different toolchain on a different date, and nothing below is claimed as a
1.100.1 run.

## Measurements

### `check-cuda` — device probe and stock fixture gate

```text
$ cargo run --release --features cuda -- check-cuda
CUDA device 0: NVIDIA GeForce RTX 3050 Ti Laptop GPU, sm_86, driver=proprietary (proc_version), nvrtc=13.5
FP32 matvec 257x17: max_abs_delta=0.00000000e0
resident FP32 matvec 257x17 round 1: max_abs_delta=0.00000000e0
resident FP32 matvec 257x17 round 2: max_abs_delta=0.00000000e0
resident FP32 matvec 257x17 round 3: max_abs_delta=0.00000000e0
resident activation width 257 A-first: max_abs_delta=0.00000000e0
resident activation width 257 B-first: max_abs_delta=0.00000000e0
resident activation width 257 A-reuse: max_abs_delta=0.00000000e0
resident activation width 257 B-reuse: max_abs_delta=0.00000000e0
resident activation width 257 A-repeat: max_abs_delta=0.00000000e0
bigram: prepared logits max_abs_delta=0.00000000e0, generation=Generation { tokens: [1, 2], stop: Eos }
residual: prepared logits max_abs_delta=0.00000000e0, generation=Generation { tokens: [2, 1], stop: Eos }
contextual: prepared logits max_abs_delta=0.00000000e0, generation=Generation { tokens: [1], stop: Eos }
contextual [1, 0]: prepared logits max_abs_delta=0.00000000e0, generation=Generation { tokens: [2], stop: Eos }
contextual [2, 0]: prepared logits max_abs_delta=0.00000000e0, generation=Generation { tokens: [1], stop: Eos }
CUDA parity PASS (atol=0.00001, rtol=0.00001)
```

Exit 0. Fourteen parity lines, every one exactly `0.00000000e0`. Wall: 0.590 s
on the first run (cargo plus run); the built binary alone measured 0.307 s and
0.292 s on two further runs, both ending in the parity PASS line.

Device facts printed by the probe, as numbers only: device ordinal 0, `sm_86`,
driver kind `proprietary (proc_version)`, NVRTC generation `13.5` (the engine
reports the `libnvrtc` generation, `nvrtc-sel-03`).

### Fixture kernels — `run cuda <fixture>`

```text
$ cargo run --release --features cuda -- run cuda bigram
backend=cuda model=bigram tokens=[1, 2] stop=Eos
wall=0.324 s
$ cargo run --release --features cuda -- run cuda residual
backend=cuda model=residual tokens=[2, 1] stop=Eos
wall=0.319 s
$ cargo run --release --features cuda -- run cuda contextual
backend=cuda model=contextual tokens=[1] stop=Eos
wall=0.318 s
```

All three exit 0, tokens identical to the CPU fixtures. The wall times are
process wall time including the cargo invocation; they are not latency rows and
support no throughput claim (the fixtures are tiny and clock-unstable by
construction).

### Real-toolkit NVRTC pair — the cell's own `libnvrtc`

```text
$ RUSTILIO_NVRTC_FIXTURE=/opt/cuda/lib64/libnvrtc.so.13.5.79 \
    cargo test --locked --features cuda --test preflight_bin_test -- --ignored
running 2 tests
test real_pin_compiles_to_pinned_selection ... ok
test real_discovery_compiles_to_discovered_selection ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.09s
```

Both compile-success paths pass against the cell's real toolkit
(`libnvrtc.so.13.5.79`), with no double standing in for success (D-REV-2).
Wall 3.305 s including the test-profile build.

### Full suites — the cell's baseline

```text
$ cargo test --locked --features cuda
... 49 test binaries ...
passed: 97  failed: 0  ignored: 2
```

Exit 0, wall 2.065 s. The two ignored tests are the fixture-gated real-toolkit
pair in `tests/preflight_bin_test.rs`; they are `NOT_RUN` in this form and were
measured separately above with the fixture pin set.

```text
$ cargo test --locked
... 49 test binaries ...
passed: 63  failed: 0  ignored: 0
```

Exit 0, wall 1.411 s.

For honesty about the delta from tracked numbers: the `93 passed` figure quoted
in older change rows was measured at an earlier base commit. At this base
commit the same `--features cuda` command passes **97** tests, and the identical
command in the reference checkout at the same base commit also reports
**97 passed, 0 failed, 2 ignored** — so the difference is the commit, not the
cell.

## What this measures

- The stock driver on this cell accepts the engine's PTX and runs the full
  `check-cuda` gate: FP32 matvec, resident matvec reuse, resident activation
  pipelines, and the bigram/residual/contextual prepared-logit fixtures, all
  byte-exact at atol = rtol = 1e-5.
- Both real-toolkit NVRTC compile-success paths pass on this cell's own
  `libnvrtc` (13.5.79): pin and discovery.
- The default and `--features cuda` suites are green at this base commit, on a
  stock driver, with a user-level stable toolchain.

## What this does not measure (`NOT_RUN` on this cell)

- **Alternate driver (nvdriver):** `NOT_RUN` by authorization. Loading the
  module mutates the host (`drv-sel-06`); no module was built, loaded or
  unloaded, and no `nvdriver`-lane row exists.
- **P5 qualification of any kind:** `NOT_RUN` by authorization. P5.1a/b and
  P5.2 stay on the Ada product-qualification cell under a supervised window;
  this cell confers no P5 result and no same-cell nvdriver PASS.
- **Capacity or fit, throughput, latency, thermal or sustained-load behaviour:**
  not measured. No model weights were downloaded or run; the fixture kernels are
  correctness checks, not performance rows, and the probe's clock/power/temperature
  readings are withheld as board fingerprints.
- **CUDA runtime version:** absent by design — the engine reads none
  (`drv-sel-04`).
- **Cross-cell comparison:** none, and none is implied (D-REV-3). This record is
  not evidence for the Ada or Pascal cells, and it does not displace any of
  their rows.
- **Host-level changes:** none attempted beyond the user-level toolchain and the
  clone. Driver, kernel, boot and package state were left untouched.

## Landing

The diff that carries this record adds this file and changes no source, test or
toolchain file, so every measured behaviour above is the base commit's.
