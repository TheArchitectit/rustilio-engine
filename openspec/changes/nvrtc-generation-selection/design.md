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
