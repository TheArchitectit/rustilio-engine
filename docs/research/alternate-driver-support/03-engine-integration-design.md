# Alternate driver support — engine integration design

**Date:** 2026-12-23
**Branch:** `research/alternate-driver-support`
**Scope:** research and design only. No engine source was modified, no driver or GPU state
was touched, no package was installed. Every engine citation below was read at
commit `7e0de4e`; every nvdriver citation was read at `/tmp/nvdriver-src` HEAD `1980a84`.
**Question:** if a Rustilio host runs the clean-room `nvdriver` kernel module instead of
NVIDIA's proprietary `nvidia.ko`, what — if anything — should the engine change?

---

## Bottom line

**The engine cannot select a driver, so it must not pretend to.** `nvdriver` is a
kernel-module drop-in that runs NVIDIA's *unmodified* userspace: `libcuda.so`, the PTX
JIT, NVRTC and NVML are the same binaries either way (nvdriver `README.md`, inspected).
The ABI the engine calls through `cudarc` is therefore identical on both drivers, and the
driver identity is an **environment fact the engine can observe but cannot choose**.

Recommendation: build **approach A — a small, dependency-free probe module
(`src/driver.rs`) plus one environment variable for diagnostics and fail-closed
validation**. Do not add a feature gate (B) and do not build a runtime registry (C).
A is roughly 250 source lines, needs no new dependency, changes no default behavior,
and turns an unanswerable question ("does the engine support this driver?") into a
narrow, testable one ("can the engine confirm which driver it is running on, and does
that match what the operator asserted?").

Three claims carry the recommendation, and they deserve to be stated before the design
because the whole shape follows from them:

1. **Driver identity is not a runtime choice.** The kernel module is already bound before
   the process starts. The engine can validate an operator's assertion; it cannot switch,
   prefer, or fall back to another driver. Any abstraction shaped like a *registry of
   driver backends* encodes a choice the engine does not have.
2. **The only trustworthy signals are kernel-side.** `cuDriverGetVersion` and every other
   CUDA entry point report the *userspace* version, which on nvdriver is an emulated
   NVIDIA release string. Classifying on it would misclassify every nvdriver host
   (inferred from "runs the unmodified NVIDIA userspace"). The `NVRM` banner in
   `/proc/driver/nvidia/version` is emitted by the kernel module itself and carries a
   literal marker on nvdriver (`kernel-open/nvidia/rmapi_node.c:1545`, inspected).
3. **Fail-closed means "refuse to confirm", not "guess and continue".** The existing CUDA
   backend already refuses to fall back to CPU (`src/cuda.rs:1`, inspected). The probe
   extends the same discipline upward: if an operator *forces* a driver kind and the probe
   cannot confirm it, that is an error — never a warning, never a silent downgrade to
   `auto`.

If those three claims are wrong, the design is wrong, and section 16 states the
experiment that would show it.

---

## 1. Evidence ledger

The brief asked for exact citations and honest labels. This table is the whole evidence
base for the document; anything not in it is reasoning, not observation.

| # | Claim | Where | Label |
|---|---|---|---|
| E1 | `Error` has exactly four variants: `Shape`, `Request`, `InvalidLogits`, `Backend(String)`; `Display` prefixes them and `Backend` prints raw | `src/lib.rs:42-60` | inspected |
| E2 | `Backend` defaults `prepare_pipeline`/`prepare_matvec` to host implementations; `Cpu` is the reference | `src/lib.rs:101-123`, `151-162` | inspected |
| E3 | The generation loop validates prompt/EOS/context before any model work and selects greedily with lowest-ID tie-break | `src/lib.rs:299-359`, `363-375` | inspected |
| E4 | The CUDA module's first line is "No CPU fallback" | `src/cuda.rs:1` | inspected |
| E5 | `Cuda::new` gates on `driver::sys::is_culib_present()`, then `CudaContext::new`, `name()`, `compute_capability()`, per-device `compile("compute_{major}{minor}")`, three symbol loads, one stream | `src/cuda.rs:53-84` | inspected |
| E6 | Driver-library absence produces `Error::Backend("CUDA driver library is not loadable. Install the NVIDIA driver on the GPU host; no CPU fallback was used.")` | `src/cuda.rs:58-60` | inspected |
| E7 | NVRTC absence produces a distinct message naming CUDA Toolkit 12.8 NVRTC and the library search path | `src/cuda.rs:18-22` | inspected |
| E8 | `Cuda::description` is `"device {device}: {name}, sm_{major}{minor}"` | `src/cuda.rs:82`, `86-88` | inspected |
| E9 | `check-cuda` prints `CUDA {description}` as its first line and `CUDA parity PASS (atol=..., rtol=...)` as its last | `src/main.rs:92`, `176` | inspected |
| E10 | The README states that only the final `CUDA parity PASS` line plus zero exit status satisfies the hardware gate | `README.md` ("CUDA acceptance on NVIDIA hardware") | inspected |
| E11 | All CLI errors exit 1 via `ExitCode::FAILURE` and print `error: {err}` to stderr | `src/main.rs:352-361` | inspected |
| E12 | CLI dispatch is a string match with no flags; `check-cuda` takes at most one positional argument | `src/main.rs:185-350`, `319-330` | inspected |
| E13 | `tests/cli.rs` asserts the *exact* CPU stdout line `backend=cpu model={fixture} tokens=... stop=Eos` | `tests/cli.rs:3-21` | inspected |
| E14 | `tests/cli.rs` asserts only substrings of stderr for negative paths ("device index applies only to CUDA", "built without CUDA") | `tests/cli.rs:23-41` | inspected |
| E15 | There is no `tests/backends.rs`; backend-contract coverage lives in `tests/runtime.rs`, `tests/pipeline.rs`, `tests/resident.rs` | `ls tests/` | inspected |
| E16 | `default = []`, `cuda = ["dep:cudarc"]`, `cudarc = "=0.19.10"` with `std, driver, nvrtc, dynamic-loading, cuda-12080` | `Cargo.toml:7-14`, `20` | inspected |
| E17 | The crate is `publish = false`, edition 2024, version 0.1.0 | `Cargo.toml:1-5` | inspected |
| E18 | The local gate is fmt → test → test --all-features → clippy `-D warnings` → release build --all-features → three CPU fixture runs | `scripts/check-local.sh` | inspected |
| E19 | Source files are soft-limited at 300 lines and hard-blocked at 500; test files hard-blocked at 600 | `.devgate/AGENTS.md` ("File-Size Limits") | inspected |
| E20 | `src/cuda.rs` is already 365 lines — past the soft limit, under the hard limit — and is *not* in `size_overrides` | `wc -l src/cuda.rs`; `.guardrails/scope.json` | inspected |
| E21 | Enforcing code carries `// spec: <id>` markers; requirement IDs live in `openspec/changes/<change>/specs/**` with `#### Scenario:` WHEN/THEN blocks | `.devgate/AGENTS.md` ("OpenSpec Conventions") | inspected |
| E22 | No `// spec:` marker exists anywhere in `src/` or `tests/` today | `grep -rn "spec:" src tests` | inspected |
| E23 | `openspec/specs/` does not exist; 26 directories exist under `openspec/changes/`, none named for this work | `find openspec` | inspected |
| E24 | `.guardrails/openspec/gate-config.json` is `{"specs": {}}` — no spec mapping is configured | `.guardrails/openspec/gate-config.json` | inspected |
| E25 | The registered ID namespaces are `mon-`, `gate-`, `base-`, `doc-`, `pub-`, `rel-`, `rule-`, `scan-`, `fw-ci-`, `game-`, `screen-`, `coh-`, `comm-`, `*-sec-*`; `drv-` is not among them | `.devgate/AGENTS.md` ("Requirement IDs") | inspected |
| E26 | nvdriver builds `nvidia_rs.ko`, "a drop-in replacement for NVIDIA's proprietary kernel driver that runs the **unmodified NVIDIA userspace**: `libcuda.so`, `nvidia-smi`/NVML, NVENC/NVDEC, Vulkan/OpenGL, PyTorch, cuDNN, NCCL and `llama.cpp`" | nvdriver `README.md`, "What is it about?" | inspected |
| E27 | nvdriver's `/proc/driver/nvidia/version` banner is printed with a literal `(nvdriver clean-room Rust)` suffix, on a line that still begins `NVRM version:` | `kernel-open/nvidia/rmapi_node.c:1545` | inspected |
| E28 | The reported version number is configurable and defaults to 580.178.04; observed banners include both `580.196.07` and `595.112.07` | `HANDOFF.md:835-843`; `reports/graphics-rea/R10-nvidia_rs-first-run.md:3` | inspected |
| E29 | The module name is fixed to `nvidia_rs` by the `distinct_diagnostic_module_name` gate and cannot be renamed | `tools/check_kernel_module.py:156`; `HANDOFF.md:852` | inspected |
| E30 | stock `nvidia.ko` cannot be loaded alongside `nvidia_rs` (symbol collisions in the bridges) | `HANDOFF.md:852-855` | inspected |
| E31 | `nvidia-modprobe` gates on `access("/sys/module/nvidia/initstate")`, so that path is a reliable proprietary-driver tell | `HANDOFF.md:847-853` | inspected |
| E32 | nvdriver bind-mounts `/dev/nvidia{0,ctl,-uvm}` over its own `nvidia-rs-*` misc nodes | `HANDOFF.md:843-845` | inspected |
| E33 | Ada / RTX 40-series CUDA is at "75% partial silicon": 77/77 CUDA parity digests plus UVM on RTX 4060 (AD107), 0 diffs vs stock 580.196.07 | `docs/GPU_SUPPORT_MATRIX.md` (RTX 40 row) | inspected |
| E34 | Pascal GP102/GP104 CUDA is at "75% partial silicon", verified live (the GP102 cell, GTX 1070 Ti) | `docs/GPU_SUPPORT_MATRIX.md` (GTX 10 row) | inspected |
| E35 | MPS clients fail on nvdriver (open issue #1625) | `docs/GPU_SUPPORT_MATRIX.md` (Ada workstation row) | inspected |
| E36 | **This host** runs the proprietary driver: `/proc/driver/nvidia/version` = `NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11` (no marker); `/sys/module/{nvidia,nvidia_drm,nvidia_modeset,nvidia_uvm}` present, `nvidia_rs` absent; two GPUs, `GP102 [the GP102 cell]` and `GP104 [the GP104 cell]` | read-only probe, 2026-12-23 | inspected |
| E37 | That host's GPUs are Pascal (compute capability 6.1), **not** the Ada `sm_89` the README pins for CUDA acceptance | `lspci`; `README.md`; `src/cuda.rs:40-42` | inspected / inferred |
| E38 | The embedded kernel is portable CUDA C with no architecture intrinsics; NVRTC is invoked with `fmad: Some(false)` | `cuda/matvec.cu`; `src/cuda.rs:23-31` | inspected |
| E39 | nvdriver cannot be chosen at process start; the module binding happens at kernel level before the engine runs | nvdriver `README.md`, `docs/INSTALL.md` | inferred |
| E40 | The engine has never been executed against nvdriver | no run exists in this repo | unverified |

Two honest notes on the ledger. E15 corrects the brief: there is no `tests/backends.rs`,
so "existing backend tests" means the three files named there, not a file that does not
exist. E37 is the least convenient entry: the machine this design was written on cannot
run the engine's documented CUDA acceptance gate at all, because it is a Pascal host and
the README's acceptance target is Ada. That is independent of the driver question and it
constrains what any experiment here can prove.

---

## 2. Hard constraints

These are not preferences. Each one is anchored to a file, and a design that violates one
is rejected regardless of how elegant it is.

**C1 — CUDA stays optional.** `default = []` and `cuda = ["dep:cudarc"]` (`Cargo.toml:7-8`,
E16). The default build must not name CUDA, link cudarc, or require a driver. This is the
constraint that decides where the probe module lives (section 5.2).

**C2 — CPU is the reference backend.** `Cpu` is the oracle every CUDA check compares
against (`src/main.rs:100-105`, `129-139`), and `check_parity` is the only sanctioned
comparison (`src/lib.rs:378-401`). Nothing in this change touches that relationship.

**C3 — Explicit CUDA must fail closed.** The backend's own doc comment is "No CPU
fallback" (`src/cuda.rs:1`), and the load failure says so in the message (`src/cuda.rs:59`).
The probe inherits this: a forced driver kind that cannot be confirmed is an error.

**C4 — Existing tests pass unchanged.** Concretely: `tests/cli.rs:15-19` compares the CPU
stdout line for exact equality, so the CPU output format is frozen. `tests/cli.rs:31,40`
match stderr substrings, so those two messages are frozen. Nothing else in the suite
asserts a `Cuda` string.

**C5 — The default build needs no CUDA and no GPU.** `cargo test --locked` must stay green
on a machine with no NVIDIA hardware at all — including the machine this was written on if
the driver were absent, and the [ci-node] container.

**C6 — Guardrail file-size budget.** 300 soft / 500 hard for source, 600 hard for tests
(E19). `src/cuda.rs` is at 365 (E20). It is *already* over the soft limit with no
`size_overrides` entry, so this change must not meaningfully grow it. The design target is
≤ 15 added lines in `cuda.rs` and a new module under 300.

**C7 — No new mandatory dependencies.** `cudarc` is the only CUDA dependency and it is
optional. The probe uses `std::fs`, `std::env`, and `std::io` only. No `libc` in the
library (it is a Linux-only *dev*-dependency, `Cargo.toml:31-32`).

**C8 — No CLI surface change.** `USAGE` (`src/main.rs:12`) and the dispatch match are
frozen; new flags would be a documentation and test change with no research value yet.

**C9 — The documented acceptance line is frozen.** `CUDA parity PASS (atol=..., rtol=...)`
is what the README tells operators to look for (E10). Diagnostic output must be added
*around* it, never through it.

**C10 — Do not claim driver support.** `docs/architecture.md` is explicit that the CUDA
fixture path has "build and assembly evidence, not verified model execution", and that
support claims require real-hardware verification. A probe that prints `driver=nvdriver`
proves the engine *identified* a driver, not that it *works* on one.

---

## 3. The thing being integrated with

### 3.1 The CUDA path as it exists

`Cuda::new` is a short, linear, fail-fast constructor (`src/cuda.rs:53-84`):

```
device range check (Request)            src/cuda.rs:54-56
libcuda loadability gate (Backend)      src/cuda.rs:57-60
CudaContext::new                        src/cuda.rs:61
ctx.name() / compute_capability()       src/cuda.rs:62-65
NVRTC compile for compute_{maj}{min}    src/cuda.rs:61,105  -> compile() :18-37
load three kernels                      src/cuda.rs:67-75
new_stream                              src/cuda.rs:76
build description string                src/cuda.rs:82
```

Three properties of that sequence matter for the integration:

- **It fails before any device work.** The `is_culib_present()` gate is a dynamic-loader
  probe that "launches no device work" (`src/cuda.rs:57`, and the same comment on the NVRTC
  path at `:19`). The constructor is already a chain of preconditions.
- **Every failure is already an `Error::Backend` with a stage label.** `cuda_error(stage)`
  (`src/cuda.rs:14-16`) formats `CUDA {stage}: {err:?}`. A new probe failure with its own
  error shape has to justify why it is not another `Backend` — see section 9.
- **The description is the only self-report.** `description()` (`src/cuda.rs:86-88`) is
  consumed in exactly one place, `check-cuda`'s first line (`src/main.rs:92`). No test
  asserts it. That makes it the cheapest honest place to surface driver identity.

### 3.2 What `nvdriver` actually is, in engine terms

Four facts from the ledger shape everything else:

- **Same userspace** (E26). The engine's `cudarc` dynamic-loading path opens `libcuda.so`.
  On an nvdriver host that is NVIDIA's own library talking to a different kernel module.
  There is no `nvdriver` shared object to link, no alternate header, no alternate symbol
  set. The engine's compile-time world is unchanged.
- **Same module name as far as CUDA is concerned, different module name as far as the
  kernel is concerned** (E29, E30). `nvidia_rs.ko` deliberately cannot be renamed; stock
  `nvidia.ko` cannot coexist. So module presence is a clean, mutually exclusive signal.
- **The banner keeps the `NVRM version:` prefix and appends a marker** (E27). This is the
  single most important detail in the document. A classifier that checks for `NVRM
  version:` first will label every nvdriver host "proprietary". The marker must be tested
  before the prefix, and that ordering needs its own named test.
- **The version number is meaningless for classification** (E28). nvdriver emits
  580.178.04 by default, 580.196.07 and 595.112.07 in field reports. Any logic keyed on a
  version number is wrong on day one.

### 3.3 What that means for the design space

The question "which driver is the engine talking to" has an unusual shape: the answer is
fixed before `main` runs, it is observable from `/proc` and `/sys`, it is not observable
from the CUDA API, and the engine's only legitimate responses are "proceed", "proceed with
a diagnostic label", or "refuse because the operator's assertion is false". That is a
*probe plus policy* problem, not a *polymorphism* problem. Sections 4 and 5 are the
argument; section 6 is the API.

---

## 4. Three candidate approaches

### 4.1 Approach A — pure probe module plus environment selection

**Sketch.** A new `src/driver.rs`, no feature gate, no dependency. It exposes a pure
classifier over three observations, a pure parser for `RUSTILIO_CUDA_DRIVER`, and a pure
policy enforcer. `Cuda::new` calls one function, stores the resulting `DriverInfo`, and
appends its summary to `description`. `check-cuda` prints one extra line before the frozen
PASS line. Nothing else in the engine changes.

**What it buys.**
- The operator gets an answer to the only question they can act on: *did the engine see
  the driver I think is installed?*
- A CI job or a field engineer can assert a precondition (`RUSTILIO_CUDA_DRIVER=nvdriver`)
  and get a hard failure if the assertion is false, instead of a silent misattribution of a
  later parity failure to the wrong layer.
- Every branch is testable with no filesystem, no GPU, and no process-global state, because
  the readers are injected and the env value is passed as an argument.

**What it costs.** ~250 lines of new code that does not make anything faster. An `Error`
variant (section 9.2). One more environment variable to document.

**Failure modes.**
- *Misclassification.* Mitigated by precedence (banner before module) and by making
  `Unknown` the default rather than a guess. A wrong answer is possible if nvdriver
  changes its banner; the blast radius is a wrong diagnostic string plus a spurious
  forced-mode failure, never a wrong code path — the probe gates nothing but its own
  policy check.
- *False confidence.* The biggest risk is social, not technical: someone reads
  `driver=nvdriver` and concludes "nvdriver is supported". Section 13 and C10 exist for
  this.
- *Scope creep into a backend selector.* The moment the probe result is used to choose
  code, approach C has been smuggled in through the back door.

### 4.2 Approach B — feature-gated alternative backend (`cuda-nvdriver`)

**Sketch.** Add `cuda-nvdriver = ["cuda"]` (or replace `cuda`), a second module
`src/cuda_nvdriver.rs` selected by `#[cfg]`, and a distinct `Cuda` type with compile-time
assumptions about the alternate driver — for example, refusing APIs nvdriver does not
implement, or compiling with a different tolerance because the driver's memory semantics
differ.

**Why it is attractive on paper.** It makes the assumption visible in the type system. A
binary built with `--features cuda-nvdriver` cannot accidentally be deployed to a
proprietary host, because it is a different artifact. That is a real property, and it is
the only argument in this document that pushes toward B.

**Why it fails today.** There is nothing to encode. The userspace is the same library
(E26); the engine's kernel surface is three FP32 kernels with no driver-specific behavior
(`cuda/matvec.cu`, inspected); the `Backend` trait already carries the whole device contract
(`src/lib.rs:101-130`). A `#[cfg]` split would produce two copies of identical code with
two `description` strings — a lie in the type system, which is worse than no type at all,
because it implies a distinction the runtime does not have. It also doubles the surface
that `cargo test --all-features` and `check-local.sh` must cover (E18) and adds a second
CUDA feature to a `Cargo.toml` that currently has exactly one.

**Failure modes.** Divergent copies drifting apart; a third feature combination in the
local gate's `--all-features` run that nobody exercises selectively; and the specific trap
of believing `cuda-nvdriver` means "supported on nvdriver" when the support matrix says
75% partial silicon with MPS failing (E33, E35) — a compile-time flag cannot express
partial support, so it will be read as full support.

**When B becomes justified.** Three triggers, any one of which would flip the
recommendation:
1. nvdriver grows a userspace-visible difference the engine must compile against — a
   different allocation or synchronisation contract, a different PTX ISA ceiling, or a
   device attribute that changes kernel launch parameters.
2. A release must *refuse to build* for a driver class, because shipping one binary is
   judged riskier than shipping two artifacts.
3. A support matrix must be enforced per feature, e.g. `cuda-nvdriver-min-sm`,
   `cuda-nvdriver-no-mps`.

None of the three is true in December 2026. If one becomes true, B is additive on top of
A: the probe stays as the runtime check, and the feature gate becomes the build-time one.

### 4.3 Approach C — runtime trait/registry over driver hypotheses

**Sketch.** A `trait DriverHypothesis { fn kind() -> DriverKind; fn probe(&self) -> ...;
fn adapt(&self, backend: ...) -> ...; }` with a static registry, iteration, scoring, and a
selected hypothesis installed into the backend.

**Why it is wrong here.** It models a decision the engine does not get to make (E39). The
kernel module is bound before the process exists; there is no path by which the engine
"selects" nvdriver. Worse, a registry invites the exact behavior C3 forbids: when
hypothesis one fails, the natural next line is "try hypothesis two", which is a silent
fallback with better manners. The engine's existing discipline is that a CUDA error stops
execution (`src/cuda.rs:1`; workspace poisoning at `src/cuda.rs:344-364`), and a registry
is structurally at odds with it.

**What it would be right for.** Multiple *device APIs* — CUDA today, Vulkan or a future
compute abstraction tomorrow — where the engine genuinely chooses an implementation at
runtime. That abstraction belongs at `Backend` (`src/lib.rs:101`), which already exists,
not at "driver".

**Failure modes.** Dispatch cost on a path that never varies; a registry with one entry
forever; and the strong temptation to add fallback semantics "just for robustness".

### 4.4 Comparison

| Dimension | A: probe + env | B: `cuda-nvdriver` feature | C: runtime registry |
|---|---|---|---|
| New source lines | ~250 + ~15 in `cuda.rs` | ~250 duplicated + Cargo/feature wiring | ~400+ with trait objects |
| New dependencies | none | none (but a new feature) | none |
| New public API | one module, one `Error` variant | one module, one feature, one type | traits, registry, selection type |
| Compile-time guarantee | none | artifact-level driver class | none |
| Runtime guarantee | forced-kind mismatch fails | none beyond A | "best effort" selection |
| Encodes a choice the engine has? | no — it observes | partly (build-time) | **yes, wrongly** |
| Testable without hardware | fully | fully | mostly |
| Test combinations in `check-local.sh` | unchanged | +1 feature combination | unchanged |
| Risk of silent fallback | none by construction | low | **high, by design** |
| Default-build impact | zero | zero (feature off) | zero |
| Revert cost | delete module + 17 lines | delete module + Cargo lines + docs | large |
| Fits a research branch | **yes** | marginal — presupposes a finding | no |
| Proves | engine can identify and validate | engine was built for a driver | nothing testable |

**Recommendation: A.** Ship the probe as the scaffold, keep B documented as the escalation
path with its three triggers, and record C as rejected with the reason, so the next
architect does not rediscover it.

---

## 5. Proposed `src/driver.rs`

### 5.1 Module contract

The module answers one question — *which kernel driver is expected under `libcuda.so`, and
does the operator's assertion match?* — and it answers it without I/O in its decision
functions. Everything that touches a file or the environment is at the edge and injectable.

Design rules, in priority order:

1. **Total classification.** `classify` returns a `DriverInfo` for every input combination.
   There is no error path in classification; "cannot tell" is `Unknown`, a value, not a
   failure.
2. **Failure belongs to policy, not to observation.** Only `parse_policy` and `enforce`
   return `Result`. A host with no `/proc` is not an error; an operator who *forced* a kind
   on that host is.
3. **Injected readers.** No test opens a file, sets an environment variable, or needs a
   GPU. This is also a hard requirement of edition 2024: `std::env::set_var` is `unsafe`
   there (`Cargo.toml:5`), so a test that mutates the environment is both racy and
   avoidable.
4. **Unknown is never upgraded.** No heuristic maps an unrecognised banner to a plausible
   kind.

### 5.2 Placement and gating

`pub mod driver;` **unconditionally**, not behind `#[cfg(feature = "cuda")]`.

The trade is explicit. Gating it behind `cuda` would mean the default `cargo test --locked`
run — the one every contributor and every CI lane executes first (E18) — compiles zero
lines of this module and runs zero of its tests. That is precisely the "gate that evaluated
zero inputs is not a passed gate" failure `.devgate/AGENTS.md` calls out. The module needs
nothing from `cudarc`; it uses `std::fs`, `std::env::VarError`, and `std::fmt` only, so
compiling it in a CPU-only build costs a few hundred bytes and buys real coverage in the
default gate.

The alternative (gate it, and accept that the logic is only tested under
`--all-features`) is defensible if an owner insists on the smallest possible default
surface. If that decision is taken, the test file must still run under `--all-features`
and the default-gate green must not be described as covering the probe. Recorded as
decision D5 in section 15.

### 5.3 Types

```rust
/// Which kernel driver is expected to sit under the CUDA userspace library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverKind {
    Proprietary,
    Nvdriver,
    Unknown,
}

/// Which observation produced the answer, strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverSource {
    /// `/proc/driver/nvidia/version` — the kernel module's own banner.
    ProcVersion,
    /// `/sys/module/...` presence, used only when the banner is unreadable.
    ModulePresence,
    /// Nothing readable; the kind is `Unknown`.
    None,
}

/// The probe outcome. Always present; a failed observation is `Unknown`, not an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverInfo {
    kind: DriverKind,
    source: DriverSource,
    detail: String,
}

impl DriverInfo {
    pub fn kind(&self) -> DriverKind;
    pub fn source(&self) -> DriverSource;
    /// One sanitised line: the banner text, or a short reason. Never multiline.
    pub fn detail(&self) -> &str;
    /// `"nvdriver (proc_version: ...)"` — for `Cuda::description` and `check-cuda`.
    pub fn summary(&self) -> String;
}

impl DriverKind {
    pub fn as_str(self) -> &'static str; // "proprietary" | "nvdriver" | "unknown"
}
```

`DriverInfo` derives `PartialEq` so tests can assert whole values rather than field by
field — which is also how a test proves *which branch* fired, not just that some branch
did.

### 5.4 Probe sources

```rust
/// The two file primitives the probe needs. Tests inject a map-backed implementation.
pub trait ProbeSources {
    /// First line of `path`, trailing whitespace removed. Errors are ordinary.
    fn read_first_line(&self, path: &str) -> std::io::Result<String>;
    fn exists(&self, path: &str) -> bool;
}

/// Real filesystem. The only type in this module that touches the OS.
pub struct SystemSources;

impl ProbeSources for SystemSources {
    fn read_first_line(&self, path: &str) -> std::io::Result<String> {
        let text = std::fs::read_to_string(path)?;
        Ok(text.lines().next().unwrap_or_default().trim_end().to_string())
    }
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
}
```

Two methods, both trivially fakeable. A test implementation is about ten lines over a
`BTreeMap<&'static str, &'static str>` plus a `BTreeSet` of existing paths.

### 5.5 Probe constants

```rust
pub const ENV_DRIVER: &str = "RUSTILIO_CUDA_DRIVER";

const PROC_VERSION: &str = "/proc/driver/nvidia/version";
const MODULE_NVDRIVER: &str = "/sys/module/nvidia_rs";
const MODULE_PROPRIETARY: &str = "/sys/module/nvidia/initstate";

/// Emitted by nvdriver's kernel module (rmapi_node.c:1545).
const NVDRIVER_MARKER: &str = "(nvdriver clean-room Rust)";
/// The prefix both drivers print. Checked *after* the marker.
const NVRM_PREFIX: &str = "NVRM version:";

/// Detail strings are diagnostic output; cap them so a hostile procfs cannot bloat a log.
const MAX_DETAIL: usize = 160;
```

Three notes on these constants, each of which becomes a test:

- `MODULE_PROPRIETARY` is `initstate`, not the directory `/sys/module/nvidia`. The
  directory can survive an unload in some configurations; `initstate` is what
  `nvidia-modprobe` itself gates on (E31), so using the same path means the engine and the
  vendor tool agree on what "the proprietary module is live" means.
- `NVDRIVER_MARKER` is matched as a literal substring of the first line. If nvdriver ever
  changes the string, the classifier degrades to `Unknown` — the safe direction.
- `MAX_DETAIL` exists because `detail` flows into a CLI line and a log. Truncation happens
  once, in `summary()`/constructor, never at each call site.

### 5.6 Classification: the precedence rule

```rust
/// Pure. Total. No I/O. `version` is the first line, if it could be read.
pub fn classify(version: Option<&str>, nvdriver_module: bool, proprietary_live: bool) -> DriverInfo
```

Decision order, and the reason for each step:

1. **Banner readable and contains `NVDRIVER_MARKER`** → `Nvdriver`, source `ProcVersion`.
   This check runs *first*, before the shared `NVRM version:` prefix, because an nvdriver
   banner satisfies both (E27). Getting this order wrong is the single most likely bug in
   the whole module; it has a dedicated test.
2. **Banner readable and starts with `NVRM version:`** → `Proprietary`, source
   `ProcVersion`.
3. **Banner readable but neither** → `Unknown`, source `ProcVersion`, detail
   `"unrecognised version banner"`. A future driver that prints something new lands here,
   which is correct: the engine does not know it.
4. **Banner unreadable, `nvidia_rs` module present** → `Nvdriver`, source `ModulePresence`.
5. **Banner unreadable, `nvidia/initstate` present** → `Proprietary`, source
   `ModulePresence`.
6. **Nothing** → `Unknown`, source `None`, detail `"no readable driver identity"`.

Module presence is a *fallback*, never a tiebreaker, because a loaded module is not proof
of binding. When the banner and the modules disagree, the banner wins and the disagreement
is recorded in `detail` (`"...; modules disagree"`). That is a deliberate asymmetry: the
banner is the driver describing itself; module presence is an inference from the load
state.

`classify` never reads `/dev/nvidia*`. The bind-mounts nvdriver installs (E32) make device
nodes ambiguous by construction, and the `nvidia-rs-*` private nodes are an implementation
detail rather than a contract. They are recorded in section 15 as a rejected tertiary
signal.

### 5.7 Environment parsing

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverPolicy {
    /// Accept whatever the probe finds. Default.
    Auto,
    /// Fail unless the probe confirms this kind.
    Require(DriverKind),
}

/// Parse the raw environment value. `Ok(None)` means "not set, use Auto".
pub fn parse_policy(raw: Option<&str>) -> Result<DriverPolicy>
```

Rules:

| Raw value | Result | Why |
|---|---|---|
| `None` (unset) | `Auto` | default behavior, constraint C1/C4 |
| `"auto"` (any ASCII case, surrounding whitespace trimmed) | `Auto` | explicit opt-in to the default |
| `"proprietary"` | `Require(Proprietary)` | assertion |
| `"nvdriver"` | `Require(Nvdriver)` | assertion |
| `""` after trim | `Err(Driver)` | set-but-empty is a mistake, not a request for `Auto` |
| anything else | `Err(Driver)` | **must fail, never be ignored** |

Case-insensitivity is deliberate and is decision D3. Rejecting `AUTO` buys nothing —
nothing is being ignored, and the value still maps to a known policy — while a trailing
newline from `export RUSTILIO_CUDA_DRIVER=$(cat file)` is a real footgun. The *fail-closed*
guarantee is about unknown values, and it is unaffected.

The empty-string decision is the opposite call and is equally deliberate: an empty value
carries no assertion, but it also carries evidence that someone tried to set something.
Treating it as `Auto` would silently discard that evidence, which is the exact behavior
this design exists to prevent. It fails with a message naming the three legal values.

### 5.8 The single entry point

```rust
/// Read the environment through `raw` (already fetched by the caller), probe, and enforce.
///
/// `raw` is `std::env::var(ENV_DRIVER)` passed through unchanged, so a non-UTF-8 value
/// is a `VarError::NotUnicode` here rather than a silently dropped `None`.
pub fn resolve_from(
    sources: &impl ProbeSources,
    raw: std::result::Result<String, std::env::VarError>,
) -> Result<DriverInfo>
```

Why pass the `Result` instead of calling `std::env::var` internally:

- The caller can construct it in a test, including `VarError::NotUnicode` from
  `OsStr::from_bytes(&[0xff])` on Unix — no environment mutation, no race.
- The `.ok()` trap is eliminated at the type level. `std::env::var(...).ok()` would turn a
  non-UTF-8 value into `None`, i.e. into `Auto`, i.e. into silent fallback. With this
  signature that mistake cannot be written.

Inside:

```rust
let policy = parse_policy(match raw {
    Ok(value) => Some(value.as_str()),
    Err(VarError::NotPresent) => None,
    Err(VarError::NotUnicode(_)) => {
        return Err(Error::Driver(format!(
            "{ENV_DRIVER} is not valid UTF-8; use auto, proprietary, or nvdriver")));
    }
})?;
let info = detect(sources);
enforce(policy, &info)?;
Ok(info)
```

### 5.9 Detection and enforcement

```rust
/// I/O, then `classify`. Cannot fail: an unreadable file is an observation, not an error.
pub fn detect(sources: &impl ProbeSources) -> DriverInfo;

/// Pure policy check.
pub fn enforce(policy: DriverPolicy, info: &DriverInfo) -> Result<()>
```

`enforce` is five lines of match:

| Policy | Probe says | Outcome |
|---|---|---|
| `Auto` | anything, including `Unknown` | `Ok(())` — informational only |
| `Require(k)` | `k` | `Ok(())` |
| `Require(k)` | `Unknown` | `Err(Driver("cannot confirm ..."))` |
| `Require(k)` | other known kind | `Err(Driver("expected ... found ..."))` |

The asymmetry between rows one and three is the entire point of the design: `auto` treats
ignorance as acceptable because it asserts nothing, and `Require` treats ignorance as
failure because it asserted something.

### 5.10 Size budget

| Item | Estimated lines |
|---|---|
| Module doc, imports | 12 |
| `DriverKind` + `as_str` | 22 |
| `DriverSource` | 10 |
| `DriverInfo` + accessors + `summary` | 46 |
| `ProbeSources` + `SystemSources` | 34 |
| Constants | 10 |
| `classify` | 42 |
| `parse_policy` | 26 |
| `detect` | 14 |
| `enforce` | 18 |
| `resolve_from` | 16 |
| **Total** | **~250** |

Under the 300 soft limit with room for the doc comments that make it reviewable. Tests
live in `tests/driver.rs` (hard limit 600; target ~280), *not* inline, so that the source
file stays small and the test file has its own budget.

---

## 6. Integration points

### 6.1 `Cuda::new`

Insert the probe immediately after the `is_culib_present()` gate and before
`CudaContext::new`:

```rust
// SAFETY: only tests dynamic loading, not whether a device actually works.
if !unsafe { cudarc::driver::sys::is_culib_present() } {
    return Err(Error::Backend("CUDA driver library is not loadable. ...".into()));
}
// spec: drv-detect, drv-fail-closed
let driver = crate::driver::resolve_from(&crate::driver::SystemSources, std::env::var(crate::driver::ENV_DRIVER))?;
let ctx = CudaContext::new(device).map_err(cuda_error("initialization"))?;
```

Rationale for that exact position:

- **After** the library gate, so a host with no CUDA still gets the existing message
  (E6) rather than a driver-identity message. Availability outranks identity.
- **Before** `CudaContext::new`, so a forced-kind mismatch costs no device initialisation.
  On nvdriver, cold CUDA init is reported as 9.8× faster than stock on RTX 4060
  (`docs/GPU_SUPPORT_MATRIX.md`), which is a reminder that context creation is not free on
  either driver. There is no reason to pay for it before a precondition check that can
  fail.
- The alternative — probe after context creation — would let a mismatch be reported only
  on hosts where a device already works, which hides the error on exactly the hosts where
  a misconfiguration is most likely.

Cost when the variable is unset: one `stat` of `/proc/driver/nvidia/version`, one read of
its first line, and (only if that read fails) two `stat`s under `/sys/module`. Once per
`Cuda::new`, never on an evaluation path.

### 6.2 `Cuda::description`

```rust
description: format!("device {device}: {name}, sm_{major}{minor}, driver={}", driver.summary()),
```

With the marker path this reads, for example:

```
device 0: NVIDIA GeForce RTX 4060, sm_89, driver=proprietary (proc_version: NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  Sat Nov 14 ...)
```

That is too long for a one-line CLI. `summary()` therefore emits a shortened detail:
`driver=proprietary (proc_version)`, and `detail()` remains available for the richer
report. The planned `check-cuda` output becomes:

```
CUDA device 0: NVIDIA GeForce RTX 4060, sm_89, driver=proprietary (proc_version)
driver detail: NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11
...
CUDA parity PASS (atol=0.00001, rtol=0.00001)
```

One added `println!` in `check_cuda` for the driver detail, printed after the existing
`CUDA {description}` line (`src/main.rs:92`); the frozen PASS line stays untouched (C9).
Both prints are planned, not landed: the `CUDA {description}` line already exists, the
detail line does not (`grep "driver detail" src/` is empty), and `src/main.rs:106` is the
pre-existing FP32 matvec metric print, not a diagnostic line this design adds (corrected
2026-12-25 by review D1). No test asserts either string; `tests/cli.rs` never reaches
`check_cuda` on a `cuda` build.

Also add a three-line accessor, so a future `serve-*` path can report the driver without
string-parsing the description:

```rust
pub fn driver(&self) -> &crate::driver::DriverInfo { &self.driver }
```

### 6.3 What deliberately does not change

- **`Cpu` and `run cpu ...`.** `run_model`'s `println!` (`src/main.rs:24-29`) is frozen by
  `tests/cli.rs:15-19` (E13, C4). The CPU backend has no driver and the probe never runs
  on that path.
- **The `Backend` trait.** No new method. The probe is not a capability of a backend; it is
  a property of the host. Putting `fn driver(&self)` on `Backend` would force `Cpu` to
  answer a question it cannot have.
- **`compile-ptx`.** NVRTC is userspace; it compiles whether or not a driver is loaded
  (`src/main.rs:331-341`). Driver identity is irrelevant to it. A host can legitimately
  have nvdriver and no NVRTC (E7 is a separate failure), or NVRTC and no GPU.
- **The error messages at `src/cuda.rs:21` and `:59`.** They are asserted by substring in
  the CPU-only build and documented in the README; they stay byte-identical.
- **No new CLI flag.** Decision D6.

### 6.4 Why default behavior is provably unchanged

The claim is narrow and checkable:

1. With `RUSTILIO_CUDA_DRIVER` unset, `parse_policy(None)` is `Auto`, and `enforce(Auto,
   _)` is `Ok(())` for every possible `DriverInfo`, including `Unknown`. There is no input
   for which the unset path returns an error.
2. `detect` returns `DriverInfo`, never `Result`. The only way the probe can fail a default
   build is if the probe itself were gated on a feature that is off — and it is not
   (section 5.2).
3. The default build does not compile `cuda.rs` at all, so the `Cuda` changes cannot affect
   `cargo test --locked`.
4. The CPU CLI output string is untouched, so `tests/cli.rs` passes without modification
   (C4).
5. `cargo clippy --all-targets --all-features -- -D warnings` (E18) must stay green; the
   module uses no `unwrap`, no `panic!`, no `as` cast that clippy flags, and no
   `std::env::set_var`.

Item 1 is the load-bearing one. If a reviewer wants a single assertion to trust, it is
`auto_policy_never_fails_for_any_probe_outcome` in section 11.

---

## 7. Error taxonomy

### 7.1 The variant question

The probe needs to express three failures: unknown env value, forced-kind mismatch, and
forced-kind unconfirmable. Two options:

**Option 1 — reuse `Error::Backend`.** Zero changes to `src/lib.rs`. The message carries a
`driver selection:` prefix. Downside: a caller cannot distinguish "the driver assertion is
false" from "the GPU failed to initialise" without string matching, and a test asserting
`matches!(err, Error::Backend(_))` would pass for the wrong reason — a weak test by the
standard in `.devgate/AGENTS.md`.

**Option 2 — add `Error::Driver(String)`.** One variant, one `Display` arm:

```rust
// src/lib.rs
Driver(String),
...
Self::Driver(msg) => write!(out, "driver selection: {msg}"),
```

Source-compatibility: the enum is public and not `#[non_exhaustive]`, so adding a variant
is technically breaking for an exhaustive `match`. In-repo, every use is either the
`Display` impl or a `matches!` pattern (`src/main.rs:59`, `src/cuda.rs` error paths,
`tests/*`), none of which is exhaustive, so nothing breaks. The crate is `publish = false`
(E17), so there is no downstream semver obligation. This is recorded as decision D2.

**Recommendation: Option 2.** The taxonomy below depends on the distinction being visible
to tests; that is the whole reason to have a taxonomy rather than a pile of strings.

### 7.2 The table

Every row's exit behavior is the same — `error: {msg}` on stderr and exit 1
(`src/main.rs:352-361`, E11). There is no differentiated exit-code scheme, and section 15
records the decision not to add one.

| # | Condition | Variant | Exit | Message (verbatim shape) |
|---|---|---|---|---|
| 1 | Built without the `cuda` feature | `Backend` | 1 | `this binary was built without CUDA; rebuild with --features cuda` *(unchanged, `src/main.rs:180-183`)* |
| 2 | `libcuda.so` not loadable | `Backend` | 1 | `CUDA driver library is not loadable. Install the NVIDIA driver on the GPU host; no CPU fallback was used.` *(unchanged, `src/cuda.rs:59`)* |
| 3 | NVRTC not loadable | `Backend` | 1 | `CUDA NVRTC is not loadable. Install CUDA Toolkit 12.8 NVRTC and check the library search path.` *(unchanged, `src/cuda.rs:21`)* |
| 4 | `RUSTILIO_CUDA_DRIVER` set to an unrecognised value | `Driver` | 1 | `driver selection: RUSTILIO_CUDA_DRIVER="vulkan" is not a known driver; use auto, proprietary, or nvdriver` |
| 5 | Variable set but empty | `Driver` | 1 | `driver selection: RUSTILIO_CUDA_DRIVER is set but empty; use auto, proprietary, or nvdriver` |
| 6 | Variable is not valid UTF-8 | `Driver` | 1 | `driver selection: RUSTILIO_CUDA_DRIVER is not valid UTF-8; use auto, proprietary, or nvdriver` |
| 7 | Forced `proprietary`, probe found nvdriver | `Driver` | 1 | `driver selection: expected proprietary, found nvdriver (proc_version: ...)` |
| 8 | Forced `nvdriver`, probe found proprietary | `Driver` | 1 | `driver selection: expected nvdriver, found proprietary (proc_version: ...)` |
| 9 | Forced either, probe could not tell | `Driver` | 1 | `driver selection: cannot confirm nvdriver: no readable driver identity; unset RUSTILIO_CUDA_DRIVER to run in auto mode` |
| 10 | `auto`, probe could not tell | **none** | 0 | proceeds; `driver=unknown (none)` appears in the description |
| 11 | nvdriver present, device unsupported or bring-up fails | `Backend` | 1 | `CUDA initialization: ...` — the engine reports the CUDA failure and does **not** attribute it to the driver |
| 12 | Device ordinal out of range | `Request` | 1 | `device index is out of range` *(unchanged, `src/cuda.rs:54-56`)* |
| 13 | Parity outside tolerance | `Backend` | 1 | `parity failed at index N: CPU x, backend y, tolerance z` *(unchanged, `src/lib.rs:394-397`)* |

Row 9's message deliberately ends with the escape hatch: the operator who forced a kind
gets told exactly how to stop forcing it. That is not a fallback — the process still fails
— but it distinguishes "your assertion is wrong" from "your host is broken".

Row 11 is the honesty row. When nvdriver's bring-up fails, the engine knows only that a
CUDA call failed. Attributing it to the driver would be exactly the kind of unverified
claim `docs/architecture.md` forbids. The diagnostic line printed by `check-cuda`
(`driver=nvdriver`) gives the reader the context without the engine asserting causation.

Row 10 is where a careless implementation becomes a silent fallback. In `auto` mode, an
unreadable `/proc` inside a container is normal, so failing would make the engine unusable
in containers for no benefit. Reporting `unknown` and continuing is correct *because the
operator asserted nothing*. The moment an operator asserts something, rows 7–9 apply.

### 7.3 What is deliberately absent

- No `DriverUnavailable` variant. Absence of a driver is already `Backend` row 2, with a
  better message than anything new would produce.
- No retry, no fallback, no "try the other kind". There is no code path from a probe
  outcome to a backend choice (C3, section 4.3).
- No warning-level diagnostic on stderr for row 10. Warnings on a normal container run are
  noise; the description line is the diagnostic channel.

---

## 8. CLI, environment, and configuration precedence

### 8.1 The precedence chain

There is exactly one input today, and the design keeps it that way:

| Rank | Source | Status |
|---|---|---|
| 1 | `--driver <kind>` CLI flag | **not implemented** — decision D6 |
| 2 | `RUSTILIO_CUDA_DRIVER` | implemented by this design |
| 3 | compiled default `Auto` | implicit |

If a CLI flag is ever added, it precedes the environment variable, because the more local
and more explicit input wins. Naming it `--driver` rather than `--cuda-driver` keeps the
door open for a future non-CUDA device selector, but that is speculation and is why D6
defers it.

No configuration file. A config file would introduce a third precedence level, a parser,
a schema, and a failure mode where a stale file silently contradicts the environment — for
a single enum with three values. Rejected.

### 8.2 Value table

| `RUSTILIO_CUDA_DRIVER` | Policy | Probe result | Outcome | `driver=` in description |
|---|---|---|---|---|
| unset | `Auto` | proprietary | run | `proprietary (proc_version)` |
| unset | `Auto` | nvdriver | run | `nvdriver (proc_version)` |
| unset | `Auto` | unknown | run | `unknown (none)` |
| `auto` | `Auto` | any | run | as above |
| `AUTO` | `Auto` | any | run | as above (case-insensitive, D3) |
| ` proprietary ` | `Require(Proprietary)` | proprietary | run | `proprietary (proc_version)` |
| `proprietary` | `Require(Proprietary)` | nvdriver | **error 7** | — |
| `proprietary` | `Require(Proprietary)` | unknown | **error 9** | — |
| `nvdriver` | `Require(Nvdriver)` | nvdriver | run | `nvdriver (proc_version)` |
| `nvdriver` | `Require(Nvdriver)` | proprietary | **error 8** | — |
| `nvdriver` | `Require(Nvdriver)` | unknown | **error 9** | — |
| `` (empty) | — | — | **error 5** | — |
| `vulkan` | — | — | **error 4** | — |
| non-UTF-8 bytes | — | — | **error 6** | — |

Twelve of the fourteen rows are reachable in a test with a map-backed `ProbeSources` and a
literal `Result<String, VarError>`; none requires a GPU, a driver, or an environment
mutation. The two that need real hardware are the ones that assert a *specific* kind on
*this* host, and those are `#[ignore]`d (section 11.4).

### 8.3 A note on process-global state

`std::env::set_var` is `unsafe` in edition 2024 (`Cargo.toml:5`), and the repo denies
`unsafe_op_in_unsafe_fn` (`Cargo.toml:28`). Any test design that mutates the environment
would need an `unsafe` block in a test, would be racy against the parallel test harness,
and would violate the spirit of "no unsafe without a reason" that the neighbouring
nvdriver repository states explicitly in its own `AGENTS.md`. The injected-value API in
section 5.8 exists so that no test ever needs to.

---

## 9. Test matrix

### 9.1 Unit and integration tests (`tests/driver.rs`)

Every row names the mutation it kills. A test that would still pass after deleting the
line it is supposed to protect is not in this table.

| # | Test name | Input | Assertion | Kills |
|---|---|---|---|---|
| T1 | `nvdriver_banner_wins_over_shared_nvrm_prefix` | `"NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.196.07  Release Build  (nvdriver clean-room Rust)"` | `kind == Nvdriver`, `source == ProcVersion` | checking `NVRM version:` before the marker |
| T2 | `proprietary_banner_classifies_as_proprietary` | `"NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  Sat Nov 14 01:55:18 UTC 2026"` | `kind == Proprietary`, `source == ProcVersion` | a classifier that matches any `NVRM` line as nvdriver |
| T3 | `unrecognised_banner_is_unknown_not_guessed` | `"some future driver 1.0"` | `kind == Unknown`, `source == ProcVersion`, `detail` contains `unrecognised` | any "contains `NVRM` anywhere" heuristic |
| T4 | `empty_banner_is_unknown` | `Some("")` | `kind == Unknown` | `is_some()` treated as an answer |
| T5 | `module_presence_is_a_fallback_only` | `None`, `nvdriver_module = true`, `proprietary_live = true` | `kind == Nvdriver`, `source == ModulePresence` | module presence outranking a (missing) banner in the wrong order, and the two-module tie |
| T6 | `module_fallback_prefers_nvdriver_when_both_present` | `None`, both true | `kind == Nvdriver` | an ambiguous tie resolving to proprietary |
| T7 | `no_signals_is_unknown_with_none_source` | `None, false, false` | `kind == Unknown`, `source == None` | a default of `Proprietary` |
| T8 | `banner_and_modules_disagree_records_the_disagreement` | proprietary banner, `nvdriver_module = true` | `kind == Proprietary`, `detail` contains `disagree` | silent disagreement swallowing |
| T9 | `version_number_is_never_used_for_classification` | nvdriver marker with `595.112.07`; proprietary banner with `580.178.04` | T1/T2 kinds respectively | any version-range heuristic (E28) |
| T10 | `parse_accepts_auto_proprietary_nvdriver` | `"auto"`, `"proprietary"`, `"nvdriver"` | `Auto`, `Require(Proprietary)`, `Require(Nvdriver)` | a parser that only handles one value |
| T11 | `parse_is_case_insensitive_and_trims` | `"AUTO"`, `" nvdriver\n"` | `Auto`, `Require(Nvdriver)` | naive `==` comparison |
| T12 | `parse_rejects_unknown_value` | `"vulkan"`, `"git"`, `"nvdrver"` | `Err(Error::Driver(msg))`, `msg` contains the value and all three legal values | fallback-to-auto on garbage |
| T13 | `parse_rejects_empty_value` | `""`, `"   "` | `Err(Error::Driver(_))` | `unwrap_or(Auto)` |
| T14 | `resolve_rejects_non_unicode_env` | `Err(VarError::NotUnicode(OsStr::from_bytes(&[0xff])))` | `Err(Error::Driver(msg))`, `msg` contains `UTF-8` | `std::env::var(..).ok()` |
| T15 | `auto_policy_never_fails_for_any_probe_outcome` | `Auto` × {Proprietary, Nvdriver, Unknown} × all three sources | `enforce` is `Ok(())` in all nine | an `Auto` arm that errors on `Unknown` |
| T16 | `forced_kind_matches_and_runs` | `Require(Nvdriver)` + nvdriver info | `Ok(())` | an `enforce` that rejects valid confirmation |
| T17 | `forced_mismatch_fails_closed` | `Require(Nvdriver)` + proprietary info | `Err(Driver)`, message names both kinds | a warning instead of an error |
| T18 | `forced_kind_with_unknown_probe_fails_closed` | `Require(Proprietary)` + Unknown | `Err(Driver)`, message contains `cannot confirm` | treating `Unknown` as "probably fine" |
| T19 | `detect_reads_the_banner_first_and_skips_module_stats_when_it_succeeds` | map source that panics on `exists` | `Ok` classification, `source == ProcVersion` | probing `/sys` unconditionally, i.e. wasted I/O and a precedence bug |
| T20 | `detect_survives_unreadable_proc_and_uses_modules` | `read_first_line` returns `Err(PermissionDenied)` | `kind == Nvdriver`, `source == ModulePresence` | propagating the `io::Error` as a failure |
| T21 | `summary_is_single_line_and_bounded` | banner longer than `MAX_DETAIL` | `summary()` contains no `\n`, length ≤ bound | log injection via a hostile banner |
| T22 | `probe_gates_nothing_but_policy` | `Cuda`-free: `resolve_from` with `Auto` on an unknown host | `Ok`, and the returned `kind` is not used to select any code path (asserted by the absence of any such API: the module exports no selector) | scope creep toward approach C |

T22 is unusual: it asserts a *negative* API property. It is included because the most
likely future regression is not a wrong branch but a well-meaning addition of
`driver::select_backend()`. A compile-fail test would be stronger; a doc-level rule plus a
review checklist item is the practical substitute, recorded in section 13.

### 9.2 Negative-path tests that must not be "assert is_err"

`.devgate/AGENTS.md` forbids presence-only and round-trip tests. The rule applied here:

- Every error assertion names the **variant** and a **substring of the message**.
- Every success assertion names the **kind** *and* the **source**, so a test cannot pass
  because a different branch happened to produce the same kind.
- T12 asserts the message contains the offending value *and* all three legal values, so a
  generic "invalid value" message fails the test.

### 9.3 Tests that touch the real system

Two, both cheap and both `#[ignore]`d by default so `cargo test --locked` stays
deterministic on any host:

| Test | Gate | Assertion |
|---|---|---|
| `system_sources_returns_a_driver_info_without_panicking` | `#[ignore = "reads host /proc and /sys"]` | returns a `DriverInfo`; asserts nothing about the kind |
| `system_sources_matches_the_documented_host_kind` | `#[ignore = "requires a known host driver"]` | on a host labelled proprietary, `kind == Proprietary` |

The first is deliberately weak: on an arbitrary CI host the kind is unknown, and asserting
it would be a coin flip. The second is the real check, and it is gated because it only
means something on a host whose driver you already know. Running the first without the
second is honest; running the second and calling it a general test is not.

### 9.4 Hardware-gated tests

| Test | Gate | What it proves |
|---|---|---|
| `cuda_reports_driver_line_before_parity` | `--features cuda`, `#[ignore]` | `check-cuda` prints `driver=` before the frozen PASS line |
| `forced_mismatch_does_not_initialise_a_device` | `--features cuda`, `#[ignore]` | forcing the wrong kind exits 1 without a `CUDA initialization` line, i.e. the probe really is before `CudaContext::new` |
| `forced_kind_matches_on_a_known_host` | `--features cuda`, `#[ignore]` | the correct assertion succeeds and parity still passes |

The second is the one that proves the *ordering* claim in section 6.1. Without it, that
claim is a code-reading inference. With it, it is observed behavior.

### 9.5 Avoiding vacuous green

Concretely, for this change:

- **No test asserts a literal against itself.** T1/T2 build their inputs from the strings
  documented in E27/E36, but the assertion is on the classifier's output, not on the input.
- **One code path.** Tests call the same `classify`, `parse_policy`, `enforce`, and
  `resolve_from` that `Cuda::new` calls. There is no test-only copy (`.devgate/AGENTS.md`:
  "Expose a seam ... instead of copies of it").
- **The default gate must actually run these tests.** That is the argument in section 5.2
  for an ungated module; if D5 goes the other way, the default-gate green must not be
  described as covering the probe.
- **A green `cargo test` on a host with no GPU says nothing about the CUDA path.** The
  traceability table in section 12 marks the hardware rows `NOT_RUN` with their blocker,
  per the repo's NOT_RUN rule.
- **Mutation check before merge.** Delete the `NVDRIVER_MARKER` branch → T1, T5, T6, T9,
  T16, T19 must fail. Delete the `enforce` mismatch arm → T17, T18 must fail. Change
  `Auto` to require confirmation → T15 must fail. If any of those deletions leaves the
  suite green, the suite is decorative.

---

## 10. Spec and guardrail mapping

### 10.1 Requirement IDs

The `drv-*` namespace is proposed, and it is **not** in the registered list (E25). Two
consequences, both stated plainly:

- The IDs below are **drafts**. They cannot be published until either the namespace is
  registered in the change proposal and `.guardrails/openspec/gate-config.json` (currently
  `{"specs": {}}`, E24), or the owner decides to reuse `base-*`/`doc-*`. Decision D7.
- Nothing in `openspec/changes/` corresponds to this work yet (E23). This document is the
  proposal's design section, written ahead of the change package.

| ID | Requirement | Marker site | Bound test | Status |
|---|---|---|---|---|
| `drv-detect` | The engine SHALL classify the CUDA kernel driver as `proprietary`, `nvdriver`, or `unknown`, and SHALL record which observation decided it | `src/driver.rs` `classify`; `src/cuda.rs` probe call | T1–T9, T19–T20 | BEHAVIOR-PENDING |
| `drv-precedence` | The NVRM banner SHALL outrank module presence; the nvdriver marker SHALL be tested before the shared `NVRM version:` prefix | `src/driver.rs` `classify` | T1, T5, T19 | BEHAVIOR-PENDING |
| `drv-env-parse` | An unrecognised, empty, or non-UTF-8 `RUSTILIO_CUDA_DRIVER` value SHALL fail; it SHALL NOT be ignored | `src/driver.rs` `parse_policy`, `resolve_from` | T12–T14 | BEHAVIOR-PENDING |
| `drv-fail-closed` | A forced driver kind that the probe cannot confirm SHALL be an error | `src/driver.rs` `enforce` | T17, T18 | BEHAVIOR-PENDING |
| `drv-auto-informational` | In auto mode an unconfirmable driver SHALL be reported, not fatal | `src/driver.rs` `enforce` | T15 | BEHAVIOR-PENDING |
| `drv-describe` | `Cuda::description` SHALL carry the driver kind and the deciding source | `src/cuda.rs:82` | unit + `cuda_reports_driver_line_before_parity` | BEHAVIOR-PENDING |
| `drv-report` | `check-cuda` SHALL print the driver identity before the unchanged PASS line | `src/main.rs` `check_cuda` | `cuda_reports_driver_line_before_parity` | BEHAVIOR-PENDING |
| `drv-default` | With the variable unset, no probe outcome SHALL change behavior | `src/cuda.rs` probe call | T15; `tests/cli.rs` unchanged | BEHAVIOR-PENDING |

Markers take the form `// spec: drv-detect, drv-precedence` on the enforcing line. This
would be the first use of the marker convention in this repository (E22), which is itself
worth flagging: the mechanism is documented but has never been exercised here, so the
first change to use it should verify the gate actually reads it rather than assume.

### 10.2 Honesty about what this document is

Per the OpenSpec work procedure (`.devgate/AGENTS.md`, rule 4), every non-code
implementation is classified. This document is:

**DOC-DELIVERABLE.** It specifies behavior; it does not implement it. Therefore:

- No `drv-*` requirement may be marked `EXERCISED` on the strength of this document.
  `EXERCISED` requires named tests green at a recorded base with a sealed bundle; those
  tests do not exist yet.
- The highest state reachable from this document alone is `WIRED` — and only after the
  module exists. Today it is `BEHAVIOR-PENDING`, which the procedure defines as the red
  state: write the code or demote the claim.
- The falsifiable experiment in section 16 is a *plan*. It has not been run. E40 records
  that the engine has never executed against nvdriver, and no amount of design changes
  that.

### 10.3 File-size compliance

| File | Before | After | Limit | Verdict |
|---|---|---|---|---|
| `src/driver.rs` | — | ~250 | 300 soft / 500 hard | new file, compliant |
| `src/cuda.rs` | 365 | ~380 | 300 soft / 500 hard | **soft breach already existed** (E20); this change adds ~15 lines and does not approach 500 |
| `src/lib.rs` | 401 | ~402 | 500 hard | compliant; one enum variant |
| `src/main.rs` | 361 | ~363 | 500 hard | compliant; two `println!`s |
| `tests/driver.rs` | — | ~280 | 600 hard | new file, compliant |

The `cuda.rs` soft breach is pre-existing and is *not* fixed here. Splitting it (for
example, moving the workspace types to `src/cuda/workspace.rs`) is a separate review with
its own risk, and doing it inside a research scaffold would violate the "only in-scope
files changed" rule of the Write gate. Recorded as decision D8.

---

## 11. Rollout and compatibility

### 11.1 API surface

| Change | Kind | Impact |
|---|---|---|
| `pub mod driver` | additive | none |
| `Error::Driver(String)` | additive enum variant | source-breaking only for an exhaustive external `match`; none exists (`publish = false`, E17) |
| `Cuda::driver()` | additive | none |
| `Cuda::new` signature | unchanged | callers unaffected |
| `Backend` trait | unchanged | no implementor affected |
| CLI | unchanged | `USAGE` untouched (C8) |

There is no version bump. `version = "0.1.0"` with `publish = false` (E17) means the
audience is this repository; the honest record is the CHANGELOG entry and the change
package, not a semver number that nothing consumes.

### 11.2 Documentation

Three edits, all small:

- `README.md`, "CUDA acceptance on NVIDIA hardware": one paragraph stating that the engine
  reports which kernel driver it detected, that `RUSTILIO_CUDA_DRIVER` can assert a kind,
  and — explicitly — that detection is not a support claim.
- `docs/architecture.md`, the backends paragraph (line 17): one sentence, because that
  paragraph already describes the CUDA backend's fail-closed behavior and this is a
  continuation of it.
- This document's sibling files in `docs/research/alternate-driver-support/` (01, 02, and
  whatever follows) for the platform and compatibility analyses.

`docs/ci.md` needs no change: nothing in the gate changes.

### 11.3 Backout

Delete `src/driver.rs` and `tests/driver.rs`, remove `pub mod driver;`, remove the
`Driver` variant and its `Display` arm, remove 17 lines from `cuda.rs` and 2 from
`main.rs`. No data migration, no schema, no flag to unset on existing installs because the
variable defaults to unset. The change is designed to be revertible in one commit, which
is a property a research scaffold should have.

### 11.4 What does not get removed

- **No feature is added, so none is removed.** `cuda` remains the only CUDA feature.
- **No default is flipped later without a separate decision.** `Auto` stays the default
  forever; making `proprietary` the default would break every nvdriver host on upgrade,
  and making `nvdriver` the default would break every proprietary host. This is stated as
  a rule, not a preference.

---

## 12. Risk register

| ID | Risk | Likelihood | Impact | Mitigation | Residual |
|---|---|---|---|---|---|
| R1 | nvdriver changes or drops the `(nvdriver clean-room Rust)` banner | medium | low | Marker-first classification; module fallback; `Unknown` rather than a guess; T1/T3 | A future host reads `unknown (module_presence)` or `unknown (none)` — visible, not wrong |
| R2 | A classifier checks `NVRM version:` before the marker, silently labelling every nvdriver host proprietary | **high if unguarded** | high | T1 is a dedicated test; the ordering is documented in `classify`'s doc comment | None after T1 |
| R3 | `driver=nvdriver` output is read as a support claim | high | medium | C10; wording in README; section 7.2 row 11 forbids attribution | Social risk cannot be eliminated, only labelled |
| R4 | Probe grows into a backend selector (approach C by accretion) | medium | high | T22's negative API assertion; `driver.rs` exports no selector; review checklist item | Requires review discipline |
| R5 | `/proc` unreadable in a container makes the engine unusable | low | high | `Auto` treats `Unknown` as informational (row 10); only a *forced* kind fails | None |
| R6 | `src/cuda.rs` grows past the hard limit | low | medium | ≤ 15 added lines; D8 tracks the pre-existing soft breach | Soft breach persists |
| R7 | The `Error` variant ripples into an exhaustive match | low | low | All in-repo uses are `matches!`/`Display` (inspected); clippy in the gate | None |
| R8 | Module-name fallback breaks if nvdriver renames (it is gate-locked, E29) | very low | low | Banner is primary; fallback is secondary | None |
| R9 | The probe adds a file read to a hot path | very low | low | Called once per `Cuda::new`; no evaluation-path call | None |
| R10 | Userspace version strings are trusted for classification | medium | high | Design explicitly rejects them (E26, E28); T9 | None |
| R11 | Tests pass on a host that has neither driver, creating false confidence | **high** | medium | Section 9.3 ignores host-dependent assertions; traceability marks hardware rows NOT_RUN | Honest, not eliminated |
| R12 | The `drv-*` namespace is used before it is registered | high | low | Section 10.1 states they are drafts; D7 | Process debt if forgotten |
| R13 | This document's claims are cited as evidence of behavior | medium | high | Section 10.2 classification; every claim labelled | Requires readers to respect labels |
| R14 | nvdriver's partial CUDA coverage (75%, MPS failing) is mistaken for parity with stock | medium | high | E33/E35 cited; the engine uses no MPS and no multi-process path (inspected: single synchronous backend) | A future serving path could hit MPS |
| R15 | Someone runs the falsifiable experiment on the *wrong* host — this machine is Pascal, and the README's acceptance target is Ada | medium | medium | E37; section 16 restricts the experiment to identity, not engine parity | None |

R11 and R15 are the two that would embarrass a careless report. Both reduce to the same
discipline: state which host, which driver, and which artifact, or mark the row `NOT_RUN`.

---

## 13. Owner decisions

Each decision is stated with the alternatives, so a reviewer can overrule one without
reopening the others.

| ID | Decision | Chosen | Rejected alternative | Why |
|---|---|---|---|---|
| D1 | Approach | **A** (probe + env) | B (feature gate), C (registry) | B encodes a distinction the userspace does not have; C encodes a choice the engine cannot make |
| D2 | Error shape | new `Error::Driver(String)` | reuse `Error::Backend` | tests must distinguish an assertion failure from a device failure |
| D3 | Env case | case-insensitive, trimmed | exact lowercase match | rejecting `AUTO` protects nothing; the fail-closed rule is about unknown values |
| D4 | Probe position | after the library gate, before `CudaContext::new` | after context creation | availability outranks identity; a precondition check should cost no device init |
| D5 | Module gating | unconditional `pub mod driver` | `#[cfg(feature = "cuda")]` | the default gate must actually execute the tests |
| D6 | CLI flag | none in this change | `check-cuda --driver <kind>` | C8; the environment variable covers the research need |
| D7 | Spec namespace | propose `drv-*` and register it | reuse `base-*`/`doc-*` | the requirements are about driver selection, not the base contract; a wrong namespace is worse than process work |
| D8 | `cuda.rs` split | out of scope | split now | pre-existing soft breach (E20); splitting is a separate review risk |
| D9 | Exit codes | keep 0/1 | differentiate assertion failures (e.g. 2) | no consumer; an unused contract is a maintenance liability |
| D10 | Hardware experiment owner | platform owner with an nvdriver-capable host | this workstation | E36/E37: this host is proprietary and Pascal, so it can test classification but not the Ada acceptance path |

---

## 14. Falsifiable experiment

### 14.1 Hypothesis

Three claims, each independently falsifiable:

- **H1.** On a host running `nvidia_rs.ko`, the probe returns `Nvdriver` with source
  `ProcVersion`.
- **H2.** On a host running the proprietary module, the probe returns `Proprietary` with
  source `ProcVersion`. This host is such a host (E36) and the prediction is
  `proprietary (proc_version)` with detail beginning `NVRM version: NVIDIA UNIX x86_64
  Kernel Module  580.196.11`.
- **H3.** With a forced kind that contradicts the probe, `Cuda::new` returns
  `Error::Driver` and the process exits 1 *without* a `CUDA initialization` line, proving
  the check precedes context creation.

### 14.2 Procedure

Read-only and offline for the first two steps, which is what makes the experiment
appropriate for a research branch:

1. On any host, without a GPU: `cargo test --locked driver::` runs T1–T22. This proves the
   classifier, not the host.
2. On this host (proprietary, Pascal, E36), run the `#[ignore]`d
   `system_sources_matches_the_documented_host_kind`. H2 is confirmed or refuted. Cost:
   one file read.
3. On a host with the `cuda` feature and a device: run `check-cuda 0` twice, once with the
   variable unset and once with `RUSTILIO_CUDA_DRIVER=proprietary`. Compare the first line
   and the exit status. H3 and `drv-report` are confirmed or refuted.
4. On an nvdriver host — **not this one**, and not installed as part of this work — repeat
   step 3 with `RUSTILIO_CUDA_DRIVER=nvdriver`. H1 is confirmed or refuted.

### 14.3 Predictions and what would refute them

| Step | Predicted | Refutation |
|---|---|---|
| 1 | all T-tests pass | any T-test that passes only with the network, a GPU, or a specific host |
| 2 | `Proprietary` / `ProcVersion` | `Unknown` → the banner parser is wrong; `Nvdriver` → R2 has already happened |
| 3 (unset) | first line `... driver=proprietary (proc_version)`, exit 0, PASS line last | any change to the PASS line or a nonzero exit |
| 3 (forced `proprietary`) | exit 0, same first line | an error → `enforce` rejects valid confirmation (T16 should have caught it) |
| 3 (forced `nvdriver`) | exit 1, `driver selection: expected nvdriver, found proprietary`, **no** `CUDA initialization` line | a `CUDA initialization` line → the probe is after `CudaContext::new` (D4 violated) |
| 4 (nvdriver host) | `driver=nvdriver (proc_version)`, parity PASS on the same tolerances | `Unknown` → banner changed (R1); parity failure → a real numerical difference, which would be a finding far more important than this scaffold |

### 14.4 What the experiment cannot show

It cannot show that the engine is *supported* on nvdriver. It runs three FP32 kernels
through one prepared pipeline; nvdriver's own matrix reports CUDA at 75% for Ada and
Pascal, verified through CUDA parity suites and `llama.cpp` (E33, E34), but the engine's
own acceptance is a different artifact on different hardware (E37). Step 4 would show that
*this* engine's *fixture* path produced identical tokens on *one* nvdriver host. That is
the claim, and no larger one is licensed.

---

## 15. Rejected signals and design alternatives, recorded

So the next architect does not re-derive them:

- **`/dev/nvidia-rs-*` private nodes** — nvdriver-specific, but the public `/dev/nvidia*`
  names are bind-mounted over them (E32), so the nodes' presence depends on a systemd unit,
  not on the driver. Rejected as a signal.
- **`cuDriverGetVersion` / `cuDeviceGetAttribute`** — userspace values, identical on both
  drivers (E26). Rejected (R10).
- **Version-number ranges** — configurable and already observed at three values (E28).
  Rejected (T9).
- **PCI vendor/device IDs** — identify the *card*, not the driver. A GP102 cell exists on
  both. Rejected.
- **`nvidia-smi` output** — a subprocess, a second failure mode, and the tool is itself
  gated on `/sys/module/nvidia/initstate` in some versions (E31). Rejected: the engine
  should not shell out to identify its own runtime.
- **A config file** — section 8.1. Rejected.
- **Storing the kind in a `static`** — the probe runs once per `Cuda::new`; a global would
  add synchronisation and a test-ordering hazard for no benefit.

---

## 16. Open questions

1. **Who owns the nvdriver hardware run?** D10 assigns it to the platform owner. Without a
   host running `nvidia_rs.ko`, H1 stays unverified and `drv-detect` stays
   `BEHAVIOR-PENDING` — which is an acceptable resting state, but it must be *stated*, not
   implied.
2. **Does nvdriver's PTX JIT path differ?** Inferred no: the JIT lives in `libcuda.so`,
   which is unmodified (E26), and NVRTC is invoked with `fmad: false` (E38) so the emitted
   PTX has no fused operations for a backend to reintroduce. The inference is strong but
   it is an inference; step 4 of the experiment is the test.
3. **Should `check-cuda` gain machine-readable output?** A `--json` mode would help CI
   assert the driver line. Deferred (D6) because it is a CLI change with a documentation
   cost and no research value yet.
4. **Does the `drv-*` namespace need registering?** D7. Until then the IDs in section 10.1
   are drafts and must not be cited as published requirements.
5. **Is a soft-limit breach on `cuda.rs` acceptable indefinitely?** No, but it is not this
   change's job (D8).

---

## 17. Summary of the recommendation

Build `src/driver.rs` as a ~250-line, dependency-free probe with injected file readers and
an injected environment value; call it once from `Cuda::new` between the library gate and
context creation; append its summary to `description`; print it in `check-cuda` before the
frozen PASS line; add one `Error` variant; add `RUSTILIO_CUDA_DRIVER=auto|proprietary|nvdriver`
where an unknown value fails, a forced mismatch fails, and an unconfirmable driver fails
only when it was forced.

That is the smallest change that answers the only question this branch can actually answer
— *is the engine running on the driver the operator thinks it is* — without claiming
support the evidence does not carry, without a feature flag that would encode a distinction
the userspace does not have, and without a registry that would encode a choice the engine
cannot make.
