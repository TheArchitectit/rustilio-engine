# NVRTC generation selection — Ada mixed-toolkit cell

**Date:** 2026-12-24
**Branch:** `research/alternate-driver-support`
**Host:** build-host, Ubuntu, kernel 7.0.0-43-generic
**GPU:** RTX 4080 SUPER, `sm_89`, 16 GB
**Driver:** proprietary 580.196.07
**Toolkits present:** CUDA 13.1.1 (unversioned default), CUDA 12.4 (`libnvrtc.so.12`)

## Failure before the change

Plain `cargo run --locked --release --features cuda -- check-cuda 0` exited 1:

```text
error: CUDA PTX loading: DriverError(CUDA_ERROR_UNSUPPORTED_PTX_VERSION,
"the provided PTX was compiled with an unsupported toolchain.")
```

Forcing `LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu` (CUDA 12.4) passed. The
engine had inherited the newest toolkit, whose PTX ISA the installed driver
rejects.

## Result after the change

Same command, no environment override:

```text
CUDA device 0: NVIDIA GeForce RTX 4080 SUPER, sm_89,
driver=proprietary (proc_version), nvrtc=12.4
CUDA parity PASS (atol=0.00001, rtol=0.00001)
```

- run 1 exit 0, run 2 exit 0, both with the parity line
- every matvec/workspace/fixture delta exactly `0.00000000e0`
- forced assertion `RUSTILIO_CUDA_DRIVER=nvdriver` exits 1 before device init,
  naming the mismatch, with no parity line
- `RUSTILIO_NVRTC` is the explicit first candidate; discovery is versioned
  newest-first with unit tests for parsing, ordering and dedup

## What this proves

The engine selects an NVRTC generation the installed driver accepts on a host
with two toolkits, and reports which one produced the loaded PTX. This is the
first real multi-generation CUDA cell.

## What it does not prove

nvdriver, other GPU generations, older drivers without a compatible toolkit,
quantized kernels, model paths, throughput or multi-device. PTX acceptance is
driver-specific; the fallback is only as good as the toolkits installed.
