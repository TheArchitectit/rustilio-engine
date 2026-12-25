# NVRTC generation selection — Ada mixed-toolkit cell

**Date:** 2026-12-24
**Branch:** `research/alternate-driver-support`
**Cell:** one Ada-generation 16 GiB card, `sm_89`
**Driver:** proprietary
**Toolkits present:** CUDA 13.1.1 (unversioned default), CUDA 12.4 (`libnvrtc.so.12`)

> Sanitized tracked record. Host identity and full raw output live in the local
> infra-info drop (gitignored). The device portion was recorded outside the
> project's device envelope (bare-metal desktop) — retained as labelled history
> only; it supports no envelope-gated claim (no waiver exists).

## Failure before the change

Plain `cargo run --locked --release --features cuda -- check-cuda 0` exited 1:

```text
error: CUDA PTX loading: DriverError(CUDA_ERROR_UNSUPPORTED_PTX_VERSION,
"the provided PTX was compiled with an unsupported toolchain.")
```

Pinning `LD_LIBRARY_PATH` to the CUDA 12.4 library directory passed. The engine
had inherited the newest toolkit, whose PTX ISA the installed driver rejects.

## Result after the change

Same command, no environment override:

```text
CUDA device 0: Ada-generation 16 GiB card, sm_89,
driver=proprietary (proc_version), nvrtc=12.4
CUDA parity PASS (atol=0.00001, rtol=0.00001)
```

- run 1 exit 0, run 2 exit 0, both with the parity line
- every matvec/workspace/fixture delta exactly `0.00000000e0`
- forced assertion `RUSTILIO_CUDA_DRIVER=nvdriver` exits 1 before device init,
  naming the mismatch, with no parity line — recorded on the bare-metal desktop;
  out-of-envelope history, see the header; it supports no envelope-gated claim,
  is not a fail-closed proof, and is not a result the track relies on
- `RUSTILIO_NVRTC` is the explicit first candidate; discovery is versioned
  newest-first with unit tests for parsing, ordering and dedup

## What this records

As an inspected software behavior, the engine selects an NVRTC generation
newest-first and reports which one produced the loaded PTX; parsing, ordering
and dedup are unit-tested. The device run that first exercised selection on a
host with two toolkits is out-of-envelope history, subject to the label above,
and supports no acceptance claim.

## What it does not prove

nvdriver, other GPU generations, older drivers without a compatible toolkit,
quantized kernels, model paths, throughput or multi-device. PTX acceptance is
driver-specific; the fallback is only as good as the toolkits installed.
