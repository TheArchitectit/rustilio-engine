# PT-0040 evidence: the base, GGUF, CUDA and fixtures crates

Recorded 2026-12-31 (CPU path and compile checks; no device work). This record
supports requirement `product-core-09`.

## Layout

The engine is now a workspace with four leaf crates and the engine crate:

| Crate | Contents | Depends on |
| --- | --- | --- |
| `rustilio-base` | error/result types, `Matrix`, `Backend`, `PreparedMatvec`, model/session traits, `Generation`, `PrefillArm`, `SessionFacts`, counters, pipeline | nothing in the workspace |
| `rustilio-gguf` | GGUF reader and codecs, artifact adapters, native index, Inkling tokenizer | base |
| `rustilio-cuda` | CUDA backend, driver probe, NVRTC compatibility, soname interposer | base, GGUF |
| `rustilio-fixtures` | integer fixtures, CPU oracle, host `Cpu` backend | base, GGUF |
| `rustilio-engine` | model adapters and serving, re-exporting the moved modules | all four |

`cargo tree -p rustilio-base`, `-p rustilio-gguf` and `-p rustilio-fixtures`
show no CUDA crate or `cudarc`. The CUDA crate is the only one that names
`cudarc`.

## No call site or test change

The engine re-exports every moved module at its existing path:
`rustilio_base::*`, `rustilio_fixtures::{Cpu, fixtures, oracle}`,
`rustilio_gguf::{artifact, gguf, inkling2_tokenizer, quant_codecs,
strata_native_index}`, and the CUDA crate's `cuda`, `driver`, `nvrtc_compat`
and `cuda_soname` modules. `BackendKind` moved to the base crate and is
re-exported by `graph_state::capability`, so `crate::graph_state::BackendKind`
still resolves.

`git diff -- tests` is empty. The test files that read source paths still
find them through compatibility symlinks under `src/` that point at the new
crate locations, so no test was edited to follow the split. Model adapters
stay in the engine crate.

## Measured checks

| Command | Result |
| --- | --- |
| `cargo test --locked` | 360 passed, 0 failed |
| `cargo test --locked --all-features` | 609 passed, 0 failed |
| `cargo test --locked -p rustilio-base -p rustilio-gguf -p rustilio-fixtures` | 27 passed, 0 failed, no CUDA dependency |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | exit 0 |
| `cargo deny --all-features check` | advisories ok, bans ok, licenses ok, sources ok |
| `cargo fmt --all -- --check` | exit 0 |

The all-features total is the same 609 as before the split; the tests moved
with their modules and no test was added, removed or edited. The default
workspace run now includes the leaf crates' tests, so its total is larger
than the engine-only default run was.

## What this record does not show

No device, speed, fit or quality claim is made. The CUDA crate compiles and
its tests build; this record does not run a device qualification.