# Design

This is the reviewed shape for `G0` offline preflight. It specifies an entry
point and its invariants; it does not claim the entry point exists. Every
implementation row is unchecked in [`tasks.md`](tasks.md).

## Entry point

A single preflight function SHALL live beside the probing it unifies and SHALL
take only the injected seam plus the raw environment values the callers already
read:

```
preflight(sources: &impl ProbeSources, raw_driver: Result<String, VarError>,
          raw_nvrtc: Option<PathBuf>) -> Result<Preflight>
```

- It returns `Preflight` (the observed driver identity plus the resolved NVRTC
  selection policy) or a stage-named `Error`.
- The driver probe it performs reads only through `ProbeSources`. `raw_driver`
  is the `RUSTILIO_CUDA_DRIVER` assertion as `std::env::var` yields it, so a
  non-UTF-8 value is a hard error rather than a silent `Auto`, exactly as
  `resolve_from` (`src/driver/probe.rs:56`) already treats it. `raw_nvrtc` is
  the `RUSTILIO_NVRTC` pin as `override_path`
  (`src/nvrtc_compat/discovery.rs:60`) reads it with `var_os` -- an
  `Option<PathBuf>`, not a `String` -- so a non-UTF-8 pin that `override_path`
  accepts is not rejected here. NVRTC candidate discovery keeps its own
  filesystem and loader access (see `nvrtc-discovery-not-behind-seam`); this
  preflight does not reroute it and adds no probe I/O of its own beyond the
  NVRTC compile attempts the generation and pin stages already perform.
- It runs before any `CudaContext::new` (`src/cuda.rs:86`) and before any
  dispatch. In `Cuda::new` the call site is the current `resolve_from` position
  (`src/cuda.rs:82`), broadened to the unified preflight; the library-presence
  gate (`src/cuda.rs:77`) still outranks identity.
- It never selects a backend. Selection stays explicit in the build; the
  preflight observes and enforces.

Stage names are stable strings carried by the error so a refusal states where it
failed:

| Refusal family | Stage name |
| --- | --- |
| kernel-driver identity | `preflight/driver-identity` |
| NVRTC generation selection | `preflight/nvrtc-generation` |
| explicit NVRTC pin and its fallback decision | `preflight/nvrtc-pin` |
| unknown or mismatched identity | `preflight/identity` |

A refusal is `Error::Driver` or `Error::Backend` carrying its stage name; it is
never a value that a caller can mistake for a resolved preflight.

## The four refusal families

1. **Kernel-driver identity.** `classify` (`src/driver.rs:129`) reads the
   `/proc` banner, checking the nvdriver marker (`src/driver.rs:21`) before the
   shared `NVRM version:` prefix (`src/driver.rs:23`); `enforce`
   (`src/driver.rs:222`) refuses when `RUSTILIO_CUDA_DRIVER`
   (`src/driver.rs:18`) requires one kind and the probe finds another. Detail
   stays capped by `MAX_DETAIL` (`src/driver.rs:26`).
2. **NVRTC generation selection.** `nvrtc_compat::select`
   (`src/nvrtc_compat/mod.rs:233`) compiles candidates in order and, once a
   CUDA context exists, keeps the first PTX the device accepts; the generation
   that produced the loaded module is reported in `Cuda::description`
   (`src/cuda.rs:116`). The preflight proves only the dispatch-free half: it
   refuses when no ordered candidate compiles the kernel source. The
   device-acceptance half -- whether the driver accepts an emitted PTX through
   `ctx.load_module` (`src/cuda.rs:98`) -- needs a device, stays in `Cuda::new`
   after `CudaContext::new` (`src/cuda.rs:86`), and is the named gap
   `device-acceptance-not-in-G0`; the preflight makes no claim about it.
3. **Explicit pin and fallback decision.** A pinned `RUSTILIO_NVRTC`
   (`ENV_NVRTC`, `src/nvrtc_compat/discovery.rs:14`; `override_path`,
   `:60`; `order_candidates`, `:75`) is tried first and never re-sorted. The
   preflight reuses the offline compile path, whose one pin policy is
   first-only: a pinned candidate that fails to load or compile fails closed
   naming the pin, with no advance to a discovered candidate, exactly as the
   offline `compile_ada_ptx` (`src/cuda.rs:32-34`) calls `compile_with(&pinned)?`.
   With no pin and no resolvable generation it refuses rather than guessing a
   PTX ISA (`src/cuda.rs:37`, `no_usable_ptx`, `src/nvrtc_compat/mod.rs:264`).
   The runtime `nvrtc_compat::select` (`src/nvrtc_compat/mod.rs:246-252`)
   instead advances past a rejected candidate to the next ordered one, so the
   override behaves differently in the offline and runtime paths. That split is
   the recorded gap `GAP-DRV-07` (`docs/review-2026/gaps.md:167`), whose exit
   gate is one policy enforced in both paths; this preflight states and enforces
   the offline policy and records the gap rather than encoding a third hybrid.
4. **Unknown or mismatched identity.** `classify` returns `Unknown` for no
   readable identity and for an unrecognised banner; `enforce` refuses a
   `Require` against `Unknown` and against a mismatched kind. An explicit
   `Require(Unknown)` is an internal error and never passes.

## Probe-seam injection

`ProbeSources` (`src/driver/probe.rs:16`) is the seam for the driver probe
only: two methods, `read_first_line` and `exists`, over
`/proc/driver/nvidia/version` and `/sys/module/*`. `SystemSources` (`:23`) is
the only OS-touching implementation. A map-backed `ProbeSources`
(`tests/driver.rs` `Fake` is the existing shape) therefore proves
driver-identity refusals -- a mismatched banner or an unreadable identity --
with no file and no GPU.

NVRTC selection does not pass through this seam. `override_path`
(`src/nvrtc_compat/discovery.rs:60`) reads `RUSTILIO_NVRTC` with `var_os`;
`search_dirs` (`:128`) reads `LD_LIBRARY_PATH` and scans the toolkit roots;
`loader_visible` (`:170`) `dlopen`s `libnvrtc.so.*`. A map-backed
`ProbeSources` cannot inject a stale pin or an absent generation, so this
package does not claim it can: rerouting NVRTC discovery behind an injectable
candidate seam is the named gap `nvrtc-discovery-not-behind-seam`, and the
NVRTC forced-negative rows stay open against it.

Doubles are confined to fail-closed, refusal and error-boundary behaviour
(D-REV-2). A double may inject a mismatched banner or an unreadable identity
through `ProbeSources`; it may not stand in for a success, parity, throughput
or acceptance result, and no double runs on a device or runner. A double SHALL
NOT introduce a parallel production path, and production SHALL NOT select a
double through an environment variable, feature flag or registry
(`test-double-scope` `td-02`).

## Invariants on every refusal

- **Stage-named.** The error names which of the four stages failed.
- **No parity line.** The `CUDA parity PASS` line (`src/main.rs:176`) is absent;
  a refusal cannot be read as a numerical result.
- **No dispatch.** No context, stream, module load, kernel launch or transfer
  occurs; the refusal is reachable with no CUDA library and no device.
- **No stale pinned fixture.** A pinned path that no longer names a loadable
  NVRTC is refused; a cached or recorded generation is never accepted as the
  current selection.
- **No CPU fallback.** An explicit CUDA request that the preflight refuses
  exits non-zero; the CPU backend is never substituted (`drv-sel-01`,
  `drv-sel-02`).

## Relationship to existing spec tags

The preflight reuses, and does not renumber, the existing tags:

- `drv-sel-01` (explicit CUDA fails closed), `drv-sel-02` (CPU never
  substituted), `drv-sel-04` (probe reports only observed facts), `drv-sel-06`
  (no host driver mutation) in `src/driver.rs`;
- `nvrtc-sel-01..04` (multi-generation compile, explicit override, observed
  toolkit, fail closed) in `src/nvrtc_compat`.

`drv-pf-*` requirements sit on top as the single offline preflight contract;
where they restate a `drv-sel`/`nvrtc-sel` behaviour they cite it and add the
dispatch-free, stage-named framing.

## Boundary: G0 is not a device qualification

G0 passing is review-only and offline, with no transfer. It is not `G1`
(platform review), not `G2` (stock Pascal baseline), and not `G3` (nvdriver
same cell). A lane-ladder green row is not a plan-ladder PASS and never
substitutes for one; each gate records its own evidence. G0 satisfies none of
`D-REV-4`'s current same-cell nvdriver requirement, and it neither lifts nor
touches the `D-LI-07` HOLD.

## Open gaps

- Heavy Rust builds are paused on this host (page-cache investigation), so no
  cargo-driven evidence exists in this change. Every implementation row and its
  `cargo test` / `cargo clippy` proof is `NOT_RUN` until builds resume.
- The identity chain for this work is the previous review label
  `526f1d916d6c9eb6f981f4cbe8e168ec9f361e10`, the superseded intermediate
  run-starts `e7edb3195ac005f44141638325e726735cdc3973` and
  `a03e4123f42357c3dded2f2abe719704ac4284ce`, and the G1 review identity
  `107c1110a4d2defad8a6c8e91f38e81ead25d367` recorded in
  `docs/review-2026/g1-platform-review.md` (label, not a pin). A
  `--verify-only --expect` check reported the live upstream tip advancing past
  each earlier identity, so any nvdriver fact cited at an older SHA is
  historical and invalidated for current use; this package makes no current
  nvdriver behaviour claim.
- **device-acceptance-not-in-G0.** Whether the driver accepts a compiled PTX is
  observable only after `CudaContext::new` (`src/cuda.rs:86`) and
  `ctx.load_module` (`src/cuda.rs:98`), which is a device dispatch. G0 is
  dispatch-free, so drv-pf-03 is scoped to the dispatch-free compile refusal and
  the device-acceptance half is deferred to the gate where a device exists. The
  preflight does not claim it.
- **nvrtc-discovery-not-behind-seam.** `ProbeSources` is the driver-only seam;
  NVRTC candidate discovery and pin resolution read the environment and the
  filesystem and `dlopen` libraries directly
  (`src/nvrtc_compat/discovery.rs:60,128,170`). A map-backed `ProbeSources`
  cannot inject a stale pin or an absent generation, so the NVRTC-pin and
  NVRTC-generation forced-negative rows cannot be proven through it as written.
  Rerouting NVRTC discovery behind an injectable candidate seam is required to
  close them; this package records the gap and does not add that seam.
