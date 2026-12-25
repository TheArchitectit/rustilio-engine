# Design

## Selection

`libnvrtc` is loaded directly, not through cudarc's fixed unversioned-first
search. Candidates come from `RUSTILIO_NVRTC` (first, never re-sorted) and
versioned names found by scanning the toolkit directories plus the
loader-visible names (`ld.so.cache`, `LD_LIBRARY_PATH`), sorted by generation
descending and deduplicated by canonical path. Each is compiled with the same
source, architecture and `--fmad=false` options.

The CUDA backend compiles candidates lazily newest-first and keeps the first
module the driver accepts: an unsupported PTX version moves to the next
candidate, which is compiled only once its predecessor is rejected. All load
errors are retained and reported if no candidate loads.

`compile-ptx` emits the candidate the runtime policy would use first. A pinned
`RUSTILIO_NVRTC` is compiled alone and never silently falls back. Without a
pin, a single-toolkit install emits that toolkit's PTX (no device needed); with
several toolkits the local driver selects, as `Cuda::new` does. With several
toolkits and no device to ask, the command fails closed naming the blocker
(`set RUSTILIO_NVRTC`) rather than guessing a PTX ISA. The driver library load
prefers the real driver's soname `libcuda.so.1` over the toolkit's unversioned
link-time stub.

## Reporting and failure

`Cuda::description` appends `nvrtc=<major>.<minor>`. No candidate library,
compilation failure, or all-load failure returns `Error::Backend` naming the
toolkit path and stage. The probe does not choose a backend and never falls
back to CPU.

## Safety

FFI calls use the fixed NVRTC C API. Every created program is destroyed before
return; buffers are sized by the API before use; options/source strings are
lifetime-safe. Candidate paths are operator-controlled files, same trust as the
driver library.

## Tests

Pure tests cover versioned-name parsing, newest-first ordering and dedup. The
device proof covers a mixed 13.1/12.4 install and the forced-driver mismatch.

## Addendum 2026-12-25 (GAP-DOC-02): the research prose re-derived to this code

The CUDA path research note (`docs/research/alternate-driver-support/02-cuda-path-compatibility.md`) was written on the research branch at `7e0de4e`, before this package replaced cudarc's NVRTC presence check. Four statements in it described the branch, not this code, and are corrected there with citations to HEAD `cce13f5`:

- The 13-only miss claim. `discover()` seeds `/usr/local/cuda` and `/opt/cuda`, adds every `cuda`/`cuda-*` tree under `/usr/local` and `/opt`, the multiarch library directories and `LD_LIBRARY_PATH`, and `loader_visible()` probes `libnvrtc.so.13` before `.12`; a 13-only install is found and tried, newest generation first, and the run fails closed only when no candidate compiles the kernel source.
- "Nothing in the engine calls `nvrtcVersion`". `Toolkit::open` queries it before compiling and the accepted version is carried as `nvrtc=<major>.<minor>`; the note now says so.
- "cudarc's `.so.12`-only loader governs selection". It governs nothing at HEAD, where selection is this package's ordered candidate list; the cudarc list is kept as the branch-era premise it was.
- "No NVRTC is reported after device init". Selection is dispatch-free and runs before `CudaContext::new` in both `compile_ada_ptx` and `Cuda::new`; the note now records the two staged messages.

C10 in `03-engine-integration-design.md` is a policy constraint (do not claim driver support), not a path behaviour; it stands unchanged. The `driver-matrix.md` C10/S12 cells are branch-only artifacts with no file in this repository; they are recorded as superseded by this discovery and are not shipped docs. Exit for GAP-DOC-02: no doc states a path behaviour this code contradicts — re-derived by reading the code at `cce13f5`; no build, no device.
