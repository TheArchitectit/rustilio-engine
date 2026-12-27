# Design

This is the reviewed shape for `G0` offline preflight. It specifies an entry
point and its invariants; the 2026-12-25 addendum below records the NVRTC
candidate seam the implementation added. Every cargo-driven implementation row is unchecked; the three inspected rows a post-commit audit ticked are named in `tasks.md`
in [`tasks.md`](tasks.md).

## Entry point

A single preflight function SHALL live beside the probing it unifies and SHALL
take only the injected seams plus the raw environment values the callers already
read:

```
preflight(sources: &impl ProbeSources, nvrtc: &impl NvrtcSources,
          raw_driver: Result<String, VarError>,
          raw_nvrtc: Option<PathBuf>) -> Result<Preflight>
```

The `NvrtcSources` parameter is the 2026-12-25 addendum to the reviewed
three-argument shape, recorded in the addendum section below.

- It returns `Preflight` (the observed driver identity plus the resolved NVRTC
  selection policy) or a stage-named `Error`.
- The driver probe it performs reads only through `ProbeSources`. `raw_driver`
  is the `RUSTILIO_CUDA_DRIVER` assertion as `std::env::var` yields it, so a
  non-UTF-8 value is a hard error rather than a silent `Auto`, exactly as
  `resolve_from` (`src/driver/probe.rs:56`) already treats it. `raw_nvrtc` is
  the `RUSTILIO_NVRTC` pin as `override_path`
  (`src/nvrtc_compat/discovery.rs:60`) reads it with `var_os` -- an
  `Option<PathBuf>`, not a `String` -- so a non-UTF-8 pin that `override_path`
  accepts is not rejected here. NVRTC candidate discovery and compilation are
  now behind the `NvrtcSources` seam; `SystemNvrtcSources`
  (`src/driver/preflight.rs:47`) is the only OS-touching implementation and
  wraps the existing discovery and compile functions unchanged. The preflight
  adds no probe or library I/O of its own beyond the seam calls; ordering still
  canonicalizes the discovered candidate paths on the host filesystem.
- It runs before `CudaContext::new` on both explicit CUDA entry points and
  before any dispatch there. In `Cuda::new` the call site is the former
  `resolve_from` position (`src/driver/probe.rs:56`), broadened to the unified
  preflight; the library-presence gate (`src/cuda.rs:108`) still outranks
  identity. In the explicit `compile-ptx` command the preflight is the first
  operation after the soname anchor in `compile_ada_ptx` (`src/cuda.rs:52-61`),
  before the pin attempt (`src/cuda.rs:63-64`) and before its
  multi-toolkit/no-pin arm reaches `CudaContext::new(0)` (`src/cuda.rs:73`) and
  the module load through `nvrtc_compat::select` (`src/cuda.rs:84-88`), so
  drv-pf-01 covers that explicit CUDA request too. The 2026-12-25 #2 addendum
  records that fix.
- It never selects a backend. Selection stays explicit in the build; the
  preflight observes and enforces.

Stage names are stable strings carried by the error so a refusal states where it
failed:

| Refusal family | Stage name |
| --- | --- |
| kernel-driver identity | `preflight/driver-identity` |
| NVRTC generation selection | `preflight/nvrtc-generation` |
| explicit NVRTC pin and its fallback decision | `preflight/nvrtc-pin` |
| unreadable identity / `Require(Unknown)` | `preflight/identity` |
| known-versus-known kind mismatch | `preflight/driver-identity` |

A refusal is `Error::Driver` or `Error::Backend` carrying its stage name; it is
never a value that a caller can mistake for a resolved preflight.

## The four refusal families

1. **Kernel-driver identity.** `classify` (`src/driver.rs:134`) reads the
   `/proc` banner, checking the nvdriver marker (`src/driver.rs:26`) before the
   shared `NVRM version:` prefix (`src/driver.rs:28`); `enforce`
   (`src/driver.rs:227`) refuses when `RUSTILIO_CUDA_DRIVER`
   (`src/driver.rs:23`) requires one kind and the probe finds another. Detail
   stays capped by `MAX_DETAIL` (`src/driver.rs:31`).
2. **NVRTC generation selection.** `nvrtc_compat::select`
   (`src/nvrtc_compat/mod.rs:241`) compiles candidates in order and, once a
   CUDA context exists, keeps the first PTX the device accepts; the generation
   that produced the loaded module is reported in `Cuda::description`
   (`src/cuda.rs:183`). The preflight proves only the dispatch-free half: it
   refuses when no ordered candidate compiles the kernel source. The
   device-acceptance half -- whether the driver accepts an emitted PTX through
   `ctx.load_module` (`src/cuda.rs:155`) -- needs a device, stays in `Cuda::new`
   after `CudaContext::new` (`src/cuda.rs:141`), and is the named gap
   `device-acceptance-not-in-G0`; the preflight makes no claim about it.
3. **Explicit pin and fallback decision.** A pinned `RUSTILIO_NVRTC`
   (`ENV_NVRTC`, `src/nvrtc_compat/discovery.rs:14`; `override_path`,
   `:60`; `order_candidates`, `:75`) is tried first and never re-sorted. The
   preflight reuses the offline compile path, whose one pin policy is
   first-only: a pinned candidate that fails to load or compile fails closed
   naming the pin, with no advance to a discovered candidate, exactly as the
   offline `compile_ada_ptx` (`src/cuda.rs:63-64`) calls `compile_with(&pinned)?`.
   With no pin and no resolvable generation it refuses rather than guessing a
   PTX ISA (`src/nvrtc_compat/mod.rs:333`, `no_usable_ptx`,
   `src/nvrtc_compat/mod.rs:329`). Historically the runtime
   `nvrtc_compat::select` advanced past a rejected override to the next ordered
   candidate, so the override behaved differently in the offline and runtime
   paths. That split was the recorded gap `GAP-DRV-07`
   (`docs/review-2026/gaps.md:167`), whose exit gate is one policy enforced in
   both paths. The 2026-12-25 addendum #3 below records that the runtime path
   now enforces the same first-only policy (`select`,
   `src/nvrtc_compat/mod.rs:241-270`); the exit is on code with its offline test measured
   2026-12-27 and is tracked by the companion package
   [`nvrtc-pin-first-only`](../nvrtc-pin-first-only/proposal.md).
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

The NVRTC half is a second seam, `NvrtcSources` (`src/driver/preflight.rs:39`),
with exactly two primitives: `discovered()` returns every candidate library the
local install exposes, and `compile(path, source, architecture)` runs the NVRTC
compile for one candidate. `SystemNvrtcSources` (`:47`) wraps the existing
discovery and compile functions (`nvrtc_compat::discover` and
`nvrtc_compat::compile_with`); it is the only OS-touching implementation. The
environment and `var_os` pin read, the `LD_LIBRARY_PATH` and toolkit-root scan,
and the `dlopen` stay inside those wrapped functions and are not re-implemented
behind the seam.

NVRTC doubles are fail-closed only (D-REV-2): a double may return an empty or
an erroring candidate set, or a failing `compile`, to force the NVRTC-pin and
NVRTC-generation refusals. It may never supply a compiling candidate as a
success result. Compile-success proofs are therefore fixture-gated on a real
toolkit through the environment pin `RUSTILIO_NVRTC_FIXTURE` and carry an
`#[ignore = "..."]` attribute, matching the house pattern (for example
`tests/smollm2.rs:41-43` and `tests/inkling2.rs:50-52`).

Doubles are confined to fail-closed, refusal and error-boundary behaviour
(D-REV-2). A double may inject a mismatched banner or an unreadable identity
through `ProbeSources`; it may not stand in for a success, parity, throughput
or acceptance result, and no double runs on a device or runner. A double SHALL
NOT introduce a parallel production path, and production SHALL NOT select a
double through an environment variable, feature flag or registry
(`test-double-scope` `td-02`).

## Addendum 2026-12-25: the NVRTC candidate seam is implemented

The issue was the named gap `nvrtc-discovery-not-behind-seam`: the preflight's
only injectable seam was the driver-only `ProbeSources`, and NVRTC discovery
and compilation reached the environment, the filesystem and the loader
directly, so the NVRTC-pin and NVRTC-generation forced-negative rows could not
be exercised through an injected seam.

The fix is the `NvrtcSources` seam in `src/driver/preflight.rs` (`:39-57`): two
primitives, `discovered()` and `compile()`, with `SystemNvrtcSources` as the
only OS-touching implementation wrapping the existing `nvrtc_compat` discovery
and compile functions. The entry point (`:107-112`) takes `nvrtc: &impl
NvrtcSources`, and `resolve_nvrtc` (`:142-174`) drives both the pin and the
generation stage through it. `Cuda::new` passes `&SystemNvrtcSources`
(`src/cuda.rs:134-138`).

The scenarios force a fixed resolution of the two refusal families' overlapping
prose. A parse error and a known-versus-known mismatch resolve to
`preflight/driver-identity`; an unreadable identity and `Require(Unknown)`
resolve to `preflight/identity`; a pin load or compile failure resolves to
`preflight/nvrtc-pin`; an empty or all-failed candidate set resolves to
`preflight/nvrtc-generation`. This map follows the scenarios' own assignments:
drv-pf-02 scenario 1 places a known mismatch at the driver-identity stage, and
drv-pf-05 scenario 1 places an unreadable identity at the identity stage. The
code that realises it is the `staged(stage, err)` composition in `preflight`
(`src/driver/preflight.rs:113-139`) and the two NVRTC refusals in
`resolve_nvrtc` (`:150-173`).

The compile target is the kernel source compiled for `compute_89`, the shared
`ADA_ARCH` constant (`src/cuda.rs:15`) that the offline `compile_ada_ptx`
already uses. G0 is dispatch-free and cannot ask a device for its capability, so
it compiles the offline parity target rather than the device architecture; the
device's actual architecture is compiled after `CudaContext::new` in `select()`,
which is the `device-acceptance-not-in-G0` gap restated below.

The pin policy is first-only, following the offline `compile_ada_ptx` code
intent (`src/cuda.rs:63-64`, the pinned library compiled alone with no
fallback). At the time of this addendum the runtime `select()` still fell
through past a rejected override; the 2026-12-25 addendum #3 below records that
it now enforces the same first-only policy, with the GAP-DRV-07 exit on code
and its offline test measured 2026-12-27, tracked by the companion package
[`nvrtc-pin-first-only`](../nvrtc-pin-first-only/proposal.md).

The accepted cost is one extra small-kernel NVRTC compile per `Cuda::new`: the
preflight compiles the pinned or first compiling candidate for `compute_89`,
and the runtime `select()` after `CudaContext::new` compiles again for the
device architecture.

What stays open is unchanged by this addendum: the independent audit owns the
ticks and the two `#[ignore]`d real-toolkit tests remain `NOT_RUN`; the offline
cargo proofs themselves were measured 2026-12-27; upstream-drift keeps the
identity citations historical;
`device-acceptance-not-in-G0` keeps the module-load claim out of G0; the
GAP-DRV-07 runtime `select()` alignment was companion work at this addendum and
is recorded as exited on code (offline test measured 2026-12-27) in addendum #3
below; and G0 remains not a device qualification.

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

- The offline cargo evidence was measured 2026-12-27 at base
  `b8216611f909d5cee38f103ce96350937f191352`
  (`docs/qa/2026-12-27-driver-offline-preflight.md`): `cargo test --locked
  --features cuda` 81 passed, 0 failed and 2 ignored, and `cargo clippy --locked
  --all-targets --features cuda -- -D warnings` was clean. The two `#[ignore]`d
  real-toolkit compile-success tests remain `NOT_RUN`, and the independent audit
  owns every tick.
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
  observable only after `CudaContext::new` (`src/cuda.rs:141`) and
  `ctx.load_module` (`src/cuda.rs:155`), which is a device dispatch. G0 is
  dispatch-free, so drv-pf-03 is scoped to the dispatch-free compile refusal and
  the device-acceptance half is deferred to the gate where a device exists. The
  preflight does not claim it.
- **nvrtc-discovery-not-behind-seam** -- CLOSED by the 2026-12-25
  implementation. The `NvrtcSources` seam (`src/driver/preflight.rs:39-57`,
  passed at `src/cuda.rs:134-138`) puts NVRTC candidate discovery and compilation
  behind an injectable interface, so the NVRTC-pin and NVRTC-generation
  forced-negative rows no longer depend on a future seam. See the addendum
  above.

## Addendum 2026-12-25 #2: post-commit audit corrections

The post-commit audit at the audit commit (`10ee5e8`) escalated three defects
against the 2026-12-25 implementation (two recorded by the audit as majors, the
third re-read at HEAD during the tick pass); they are recorded as
`preflight-not-on-compile-ptx-path`, `drv-pf-07-evidence-vacuous` and
`nvrtc-refusal-names-no-path` in `traceability.md` and `tasks.md`. This
addendum records their corrections. The code and tests that realise each fix
are the implemented contract stated here; they were measured 2026-12-27
(`docs/qa/2026-12-27-driver-offline-preflight.md`) on a host without a device,
and the two `#[ignore]`d real-toolkit compile-success tests remain `NOT_RUN`.

**(a) The explicit `compile-ptx` command is routed through the preflight.**
The gap was that `compile_ada_ptx` (`src/cuda.rs:52`) reached
`CudaContext::new(0)` and the module load with no preflight, so drv-pf-01 was
false for that explicit CUDA request. The implemented contract: the preflight
call heads `compile_ada_ptx`, after the soname anchor and before the pin
attempt and the multi-toolkit/no-pin arm. It passes the same
`SystemSources` / `SystemNvrtcSources` seams, the `RUSTILIO_CUDA_DRIVER` value
and the `RUSTILIO_NVRTC` pin as `Cuda::new`, so a refusal exits before any
context, module load or selection, and the command's own compile runs only
after identity and the dispatch-free NVRTC selection pass. drv-pf-01
therefore covers both explicit CUDA entry points. The multi-toolkit arm's
former empty-candidate refusal is deleted: the preflight already refuses that
case at `preflight/nvrtc-generation`, so the arm was unreachable and its
message could only drift.

**(b) drv-pf-07 is observed at the process boundary.** The old
`refusals_carry_no_parity_line` assertion inspected an error's `Display`, but
the parity line is a `println!` on stdout (`src/main.rs:176`), so it could not
observe the scenario. The implemented contract: a process-level test drives
the built binary with a forced environment refusal (`RUSTILIO_CUDA_DRIVER` set
to an unparseable value) for both `check-cuda` and the explicit `compile-ptx`
request, and asserts the `CUDA parity PASS` line is absent from both stdout and
stderr while the process exits non-zero. Only the `compile-ptx` arm asserts the
refusal stage: its preflight runs after only the soname anchor, so the
`RUSTILIO_CUDA_DRIVER` parse is forced. The `check-cuda` arm is a
process-boundary refusal with no parity line, not proof of the env parse,
because `Cuda::new`'s library-presence gate (`src/cuda.rs:108`) precedes the
preflight and this host has no CUDA library. The forced refusal is a
fail-closed input only (D-REV-2); it stands in for no success or parity result.
The in-process text assertion stays as the API half, not the observation.

**(c) NVRTC refusals name the pin and every candidate.** `resolve_nvrtc` now
formats the pinned path into the pin-stage refusal and each ordered candidate
path with its blocker into the generation-stage refusal, satisfying drv-pf-04's
"naming the pin" and drv-pf-03's "naming each candidate's blocker". Both
refusals are variant-forced to `Error::Backend` through a `staged_backend`
composition, so a seam implementation returning `Error::Driver` or any other
variant cannot change the error family; this also closes the `staged()` NVRTC
variant residual the audit recorded at `src/driver/preflight.rs:176-185`. Both
stages are pinned by a fail-closed `DriverNvrtc` double whose `compile()`
returns `Error::Driver`, so a regression to Driver-preserving staging fails
the test. The `FakeNvrtc` failure text carries no path, so the paths a refusal
names can only come from `resolve_nvrtc`.

Residuals closed in the same pass: an exact stage-prefix assertion in
drv-pf-06s2 (`starts_with(STAGE_NVRTC_PIN)` rather than a substring match), an
always-run parse-error arm test for an invalid non-empty `RUSTILIO_CUDA_DRIVER`
(`non_utf8_driver_value` had covered only `VarError::NotUnicode`), the
preflight module's spec tag list now carrying drv-pf-10, drv-pf-11 and
drv-pf-12 (so every preflight requirement has a source marker), the ignored
discovery test now asserting the selected candidate canonicalizes to the
fixture, so another installed toolkit cannot satisfy it, the coverage map
naming the isolating pin-naming test, and the tests header no longer calling
the doubles the only seam: it states that the in-process doubles are the only
seam and that discovery's ordering canonicalizes outside it, with the process
observation in `tests/preflight_bin_test.rs`. The proof ledger is rebuilt for
the changed sources.

What stays open is otherwise unchanged: the independent audit owns the ticks and
the two `#[ignore]`d real-toolkit tests remain `NOT_RUN`, so no requirement row
moves; and
`device-acceptance-not-in-G0`, the identity-chain drift and the
not-a-device-qualification boundary above still stand. The GAP-DRV-07 runtime
`select()` alignment is no longer open on code: the 2026-12-25 addendum #3
below records its exit.

## Addendum 2026-12-25 #3: the GAP-DRV-07 exit is implemented on code

The gap was `GAP-DRV-07` (`docs/review-2026/gaps.md:167`): the offline
`compile_ada_ptx` compiled a pinned `RUSTILIO_NVRTC` alone, while the runtime
`select` pinned it first and then advanced through discovered generations after
the pin's PTX was rejected. The exit gate is one stated policy enforced in both
paths with a test.

The implemented contract: when `RUSTILIO_NVRTC` is set it is the whole
candidate set. `select` (`src/nvrtc_compat/mod.rs:241-270`) branches on
`override_path()` (`src/nvrtc_compat/discovery.rs:60`) before any discovery
call and delegates with `std::slice::from_ref(&pin)`; when pinned it never
calls `candidates()`/`discover()` or a loader probe. The first-only invariant
is enforced again at the private seam `select_from`
(`src/nvrtc_compat/mod.rs:279-314`), which takes its attempt list from the
`pinned` argument whenever it is `Some`, never from the caller's slice, so
no caller ordering can attempt a discovered candidate in place of the pin or
advance past a rejected pin. A pinned compile failure or device PTX rejection returns
`pinned_refusal` (`:319-324`), naming the pin, the retained blocker and the
fact that discovery was not tried. Unpinned order, the `no_usable_ptx` wording
and the empty-candidate refusal text are byte-identical to before. Module doc
(`:11-14`), `select` doc (`:228-240`) and the runtime call-site comment
(`src/cuda.rs:148-152`) state the single policy. An always-run `#[cfg(test)]`
seam test (`src/nvrtc_compat/pin_policy_tests.rs`, declared at `:336-337`)
proves first-only and unpinned iteration with fake closures, no real NVRTC and
no device.

The companion package
[`nvrtc-pin-first-only`](../nvrtc-pin-first-only/proposal.md) carries the
modified `nvrtc-sel-02` delta, the tasks and the traceability for this exit.
This addendum records it and changes no row: the code and test were measured
2026-12-27 by the `cargo test --locked --features cuda` run
(`docs/qa/2026-12-27-driver-offline-preflight.md`), and the two `#[ignore]`d
real-toolkit compile-success tests remain `NOT_RUN`. The preflight's own first-only offline policy is unchanged, so
the two paths now agree; drv-pf-04's parenthetical was reworded in this wave to
describe the former divergence as pre-exit and point at this exit.

## Addendum 2026-12-25 #4: the GAP-DRV-09 exit is implemented on code

`GAP-DRV-09` (`docs/review-2026/gaps.md:180`) is the F9 exposure: the process
exports a global `#[unsafe(no_mangle)]` `dlopen` (`src/cuda_soname.rs`) that
redirects exactly the unversioned `libcuda.so` and forwards every other name.
The exit gate is a test that enumerates the interposer's effect and shows only
the intended name changes, with the exposure bounded and documented.

The implemented contract, read from the code before asserting it: the alias
matches the **final path component** after the last `/`, byte-exact against
`b"libcuda.so"`, and rewrites only that component to `libcuda.so.1`, copying
every byte before it unchanged. The test module
(`src/cuda_soname.rs`, always-run `#[cfg(test)]`, no `#[ignore]`, no real
library, no real loader call) now carries:

- `driver_alias_decision_table_covers_exact_name_and_near_misses` -- the one
  intended change for the bare and path spellings; prefix-only behaviour for a
  non-final component (`libcuda.so.bak/libcuda.so`); duplicate separators and a
  non-UTF-8 prefix preserved; and pass-through for `libcuda.so.1`,
  `libcuda.so.12`, `libcuda.so.stub`, `libcuda.so.bak`, `libcuda.so64`,
  `libcuda.so64_12`, `xlibcuda.so`, `libcudart.so`, `libnvrtc.so.12`,
  `libnvidia-ml.so.1`, `libc.so.6`, empty, `/`, and the trailing-slash forms
  (`libcuda.so/`, `libcuda.so//`) whose final component is empty.
- `driver_alias_preserves_the_directory_prefix_and_other_bytes` -- the rewrite
  is the prefix plus `libcuda.so.1`, exactly two bytes longer, nothing else
  touched.
- `interposer_forwards_the_alias_first_then_the_original_name` -- runs the real
  forward (`interposed_open`, the loader passed as a function pointer) against
  recording loaders: the alias is opened first with the caller's exact flags,
  the original name is retried when the alias open fails, a near miss forwards
  directly once, and a null filename forwards. The loader is a control-flow
  double only (D-REV-2).
- `anchor_call_sites_remain_at_the_cuda_entry_points` -- reads `src/cuda.rs`
  with `include_str!` and asserts both entry points still reference
  `cuda_soname::anchor()`, so deleting one fails a test instead of silently
  un-linking the interposition.
- `exactly_one_symbol_is_interposed` -- asserts exactly one
  `#[unsafe(no_mangle)]` export and no `export_name`, so a second interposed
  symbol fails a test.

The module docs gained a `# Bound` section stating the same limits: only the
exact unversioned final component, path-preserving rewrite to `libcuda.so.1`,
original name forwarded when the alias open fails or the spelling differs,
`flags` and a null filename forwarded unchanged, no other symbol interposed,
and the anchor requirement (dropping `anchor()` silently removes the
interposition). It cites `GAP-DRV-09`.

The duplicated alias table at the old `src/cuda.rs:420-447` was removed and
replaced by a two-line pointer comment, so `src/cuda.rs` shrank from 448 to 421
lines (soft 300 / hard 500 still far away) and `src/cuda_soname.rs` is 127 and its tests live in `src/cuda_soname_tests.rs` (179)
lines (the `# Bound` docs, the split forward, and five tests).

This addendum changes no spec row and ticks no checkbox; the always-run tests
were measured 2026-12-27
(`docs/qa/2026-12-27-driver-offline-preflight.md`), and the two `#[ignore]`d
real-toolkit tests remain `NOT_RUN`. The post-commit audit owns the tick, the
proof-ledger rebuild and the provenance movement for this package.
