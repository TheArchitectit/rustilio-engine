# Proposal: one dispatch-free offline preflight for the CUDA path

## Why

`G0` is the first step of the GPU plan ladder: *offline preflight*. It is the
only ladder step that touches no device, so it is the step that makes every
later step honest. Today the driver probing already exists but is spread across
four surfaces, each enforcing its own slice with its own error text:

- `src/driver.rs` -- `classify` (the pure banner classifier), `parse_policy` and
  `enforce` for the optional `RUSTILIO_CUDA_DRIVER` assertion;
- `src/driver/probe.rs` -- `ProbeSources` / `SystemSources` / `detect` /
  `resolve_from`, the real injected seam;
- `src/cuda_soname.rs` -- the interposed `dlopen` that binds `libcuda.so` to the
  real driver soname;
- `src/nvrtc_compat` -- candidate discovery, the explicit `RUSTILIO_NVRTC` pin
  and lazy generation selection.

`Cuda::new` (`src/cuda.rs:81`) already orders them correctly (library presence,
then driver identity, then device initialization), but there is no single
dispatch-free entry point that proves the whole refusal surface at once, and no
one place that forces the driver-identity negative paths through the injected
seam. G0 gives
the ladder that one preflight: it runs before any CUDA initialization, proves
four refusal families, and can be exercised end to end with no GPU.

## What changes

- Add one offline preflight entry point that unifies and extends the existing
  probing above. It runs before any CUDA initialization, performs no device
  dispatch, and returns a stage-named, fail-closed result. Scope is both
  explicit CUDA entry points: before `CudaContext::new` in `Cuda::new`, and
  first operation after the soname anchor in the explicit `compile-ptx` command
  (`compile_ada_ptx`), ahead of its pin attempt and its multi-toolkit/no-pin
  context creation.
- Prove four refusal families through it: (i) kernel-driver identity;
  (ii) dispatch-free NVRTC compile selection (the generation selection half
  only; device acceptance is not claimed here); (iii) an explicit NVRTC pin and
  its fallback decision; (iv) unknown or mismatched identity.
- Every refusal names the failing stage, emits no parity line (observed at the
  process boundary by a test that drives the built binary with a forced
  refusal and asserts stdout and stderr carry no parity line), performs no
  device dispatch, never accepts a stale pinned fixture, and never falls back to
  CPU for an explicit CUDA request.
- Put the driver-identity forced-negative paths behind the real injected probe
  seam (`ProbeSources`) under `tests/`, with test doubles used only to prove
  fail-closed and error-boundary behaviour (D-REV-2, 2026-12-25). The
  NVRTC-pin and NVRTC-generation forced-negative paths now sit behind the
  implemented injectable candidate seam `NvrtcSources`, closing the named gap
  `nvrtc-discovery-not-behind-seam`.
- Statically inventory any stub or fixture on the preflight path that is not a
  fail-closed proof, and remove or replace it before G0 can PASS.

## What does not change

- No device run, no driver install or load, no CUDA initialization, no transfer.
- No `G1` platform-review content; the compatibility review is a separate step.
- No hardware, parity, throughput or performance claim. G0 passing is not a
  device qualification.
- The kernel source, numeric options, the CPU path and every held evidence row
  are unchanged.

## Decision references

- **D-REV-2** (doubles are fail-closed only) -- governs every forced-negative
  test this package adds: a double may inject a refusal, never a passing path.
- **D-REV-4** (nvdriver is required for P5) -- noted, not satisfied here. A
  current same-cell nvdriver PASS remains a hard P5 requirement; G0 is
  dispatch-free and confers none of it.
- **O-REV-1** (second-graph split) -- cross-package note only. G0 touches
  neither the P5.2 device path nor the P6.2a release envelope, and no result
  here is cross-credited to either.

## Capabilities

### New Capabilities

- `driver-offline-preflight`: the dispatch-free, fail-closed preflight that
  proves the driver and NVRTC refusal surface before CUDA initialization.

## Impact

The 2026-12-25 addendum implementation adds the dispatch-free preflight:
`src/driver/preflight.rs` (the `NvrtcSources` seam and `SystemNvrtcSources`), its
call sites in `src/cuda.rs` (both `Cuda::new` and the explicit `compile_ada_ptx`
command), `tests/preflight.rs` (fail-closed doubles), and
`tests/preflight_bin_test.rs` (two `#[ignore]`d real-toolkit positive tests and
the drv-pf-07 parity observation at the process boundary in a built-binary
test). The design
shape, requirement markers `drv-pf-01..12`, task rows and the traceability
matrix record the contract. Every implementation task still stays open for the independent audit's tick, but
the offline cargo evidence is no longer unmeasured: 2026-12-27 measured
`cargo test --locked --features cuda` at base
`b8216611f909d5cee38f103ce96350937f191352` with 81 passed, 0 failed and 2
ignored (`docs/qa/2026-12-27-driver-offline-preflight.md`). What remains genuinely
open: the two `#[ignore]`d real-toolkit compile-success tests, device acceptance
(`device-acceptance-not-in-G0`), and the audit's ticks. The GAP-DRV-07 runtime
`select()` alignment is no longer open on code: the 2026-12-25 addendum #3
at the end of [`design.md`](design.md) records the first-only pin policy that
now holds in both paths, implemented in `src/nvrtc_compat/mod.rs` and recorded
by the companion package
[`nvrtc-pin-first-only`](../nvrtc-pin-first-only/proposal.md). Its offline test was measured
2026-12-27, and nothing here is ticked.
