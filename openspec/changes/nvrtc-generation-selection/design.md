# Design

## Selection

`libnvrtc` is loaded directly, not through cudarc's fixed unversioned-first
search. Candidates come from `RUSTILIO_NVRTC` (first) and versioned names in
the standard toolkit directories, sorted by generation descending. Each is
compiled with the same source, architecture and `--fmad=false` options.

The CUDA backend loads compiled PTX newest-first and keeps the first module the
driver accepts. An unsupported PTX version moves to the next candidate; other
load errors are retained and reported if no candidate loads.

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
