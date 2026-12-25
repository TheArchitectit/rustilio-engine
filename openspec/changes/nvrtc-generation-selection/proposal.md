# Proposal: select an NVRTC generation the driver accepts

## Why

A host can expose several CUDA toolkits. `cudarc` loads the unversioned
`libnvrtc.so` first, which is normally the newest toolkit. A newer NVRTC can
emit a PTX ISA the installed driver rejects with
`CUDA_ERROR_UNSUPPORTED_PTX_VERSION`, even though an older installed NVRTC
would work. Measured on the mixed-toolkit host: CUDA 13.1 default fails, CUDA 12.4 succeeds.

## What changes

- Compile the kernel with every discoverable NVRTC generation, newest first.
- Load the first PTX the actual device accepts; report the selected toolkit
  version in the CUDA device description.
- Allow an explicit `RUSTILIO_NVRTC` library path.
- Fail closed when no toolkit compiles or no PTX loads; never fall back to CPU.

## What does not change

Kernel source, `fmad=false`, architecture, numeric options, dot order, the
driver identity probe, the CPU path, or any held evidence.

## Acceptance

- On the mixed-toolkit host, plain `cargo run --features cuda -- check-cuda 0` passes without
  `LD_LIBRARY_PATH` and reports `nvrtc=12.4`.
- Forced nvdriver assertion still fails before device initialization.
- Candidate ordering and name parsing have unit tests.
- No toolkit and all-load-failure paths name the blocker.
