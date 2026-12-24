# Driver / userspace / NVRTC compatibility matrix

**Date:** 2026-12-24
**Item:** queue 31 — "Driver/userspace/NVRTC compatibility matrix".
**Scope:** documentation only. No device was opened, no CUDA context, kernel,
module load, driver install, service restart, device reset or weight download was
performed by this run. Every cell is either quoted from a source named in the
ledger (§9) or explicitly `NOT_RUN`.
**Engine line:** `work/queue-wave2` `src/cuda.rs`, `src/nvrtc_compat.rs`,
`src/driver.rs`.

This matrix answers one question: **given a kernel driver, a CUDA userspace
library and an NVRTC toolkit, will this engine's CUDA path work on a given
compute capability, and what is the evidence for each answer?** It does not
claim support for any driver on any card; it records which combinations are
proven, which are impossible by construction, and which are simply unmeasured.

Evidence labels, used in every cell:

| Label | Meaning |
| --- | --- |
| **[M]** | Measured in a recorded repo run (the run log is named in the cell). Not re-measured here. |
| **[I]** | Inspected: read from this repository's source or from a pinned upstream tree. |
| **[S]** | Published NVIDIA table or release note, cited in §9. |
| **[U]** | Unverified. The text says what would settle it. |

No cell below is **[M]** in the sense of "measured by this run". This run measured
nothing; it cites measurements that earlier runs recorded.

---

## 1. The three rules that decide a cell

The engine has exactly three compatibility couplings, and each one fails
differently. A cell is green only when all three hold.

**Rule 1 — the toolkit must know the architecture.** `Cuda::new` reads the
device's compute capability and asks NVRTC for `compute_{major}{minor}`
`[S6]`, and `compile_ada_ptx()` separately pins `compute_89` `[S9]`. A toolkit
older than the architecture's first PTX ISA rejects the `--gpu-architecture`
option at compile time. The floor per architecture is §4.

**Rule 2 — the PTX ISA must be one the userspace JIT accepts.** No
`--ptx-version` is passed `[S10]`, so NVRTC emits the highest PTX ISA its
release knows: this host's 12.9.86 toolkit emits `.version 8.8` `[M]`
`docs/qa/2026-12-24-nvrtc-candidates.md:54`. `libcuda`'s JIT — which is stock
NVIDIA userspace under *both* kernel drivers `[I]`
`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:114-128`
— accepts PTX only up to the ISA of its own release. Older drivers reject newer
PTX: NVIDIA states "applications that compile device code to PTX will not work
on older drivers" `[S-3]`, and this line has the failure recorded: a 580.196.07
driver rejected PTX from a CUDA 13.1.1 toolkit with
`CUDA_ERROR_UNSUPPORTED_PTX_VERSION` `[M]`
`docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md:15`. The engine
survives that only because `compile_all` walks every candidate and loads the
first PTX the driver accepts `[S7]`; if none is accepted it fails closed with the
per-candidate error text `[S15]`.

**Rule 3 — the kernel driver and the userspace must agree on the RM version.**
Under the stock driver the pair is shipped together (`libcuda.so` →
`libcuda.so.580.196.11` on this host `[M]`
`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:41`).
Under nvdriver the userspace stays stock while the kernel module reports a
version chosen by `driver_version`, and `driver_version=auto` with
`strict_version_check=0` can make `cuInit` fail with `803
SYSTEM_DRIVER_MISMATCH` when a different version negotiates first `[I]`
`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:314`.
That failure looks like hardware and is not: see §6.

What the engine does *not* do, and therefore leaves out of every cell: it never
calls `cuDriverGetVersion`, never asserts a toolkit floor, and never checks the
driver version against the toolkit. It reports only what it used —
`driver={kind} ({source}), nvrtc={major}.{minor}` `[S8]`.

---

## 2. Axis definitions

| Axis | Values that occur in this repo | Where the value lives |
| --- | --- | --- |
| Kernel driver | stock proprietary `580.196.11` (this host), stock `580.196.07` (build-host), nvdriver (reports `580.178.04` by default) | `/proc/driver/nvidia/version`; classified by `src/driver.rs` `[S17]` `[S18]` |
| Userspace `libcuda` | stock, always from the same release as the driver's userspace | `libcuda.so.1`; the JIT that decides Rule 2 |
| NVRTC toolkit | 12.4 and 13.1.1 (build-host), 12.9.86 (this host) | discovered per `src/nvrtc_compat.rs` `[S12]`, override `RUSTILIO_NVRTC` first `[S13]` |
| Device architecture | `sm_61` (GP102/GP104), `sm_89` (AD10x), `sm_120` (GB20x) | `cuDeviceGetAttribute(75/76)` inside `CudaContext::new` `[S4]` `[S5]` |

The userspace column has no independent freedom: nvdriver runs the unmodified
NVIDIA userspace `[I]`, so NVRTC and the JIT are byte-identical across the two
kernel drivers. **Only the kernel-driver column changes**, and it changes
exactly the calls the kernel provides — context, memory, channel submit,
launch, events, UVM — not compilation.

---

## 3. Toolkit → PTX ISA → target architectures

Rows the engine can actually reach, from the published PTX ISA table `[S-1]`.
"Driver" is the branch that release requires, so it is also the branch that
accepts that ISA.

| PTX ISA | CUDA toolkit release | Driver branch | Adds, of the arches this repo names | Source |
| --- | --- | --- | --- | --- |
| 5.0 | 8.0 | r361 | `sm_{60,61,62}` — **`sm_61` first appears** | `[S-1]` |
| 7.8 | 11.8 | r520 | `sm_{80,86,87,89}` — **`sm_89` first appears** | `[S-1]` |
| 8.4 | 12.4 | r550 | — (build-host's working toolkit) | `[S-1]` |
| 8.5 | 12.5 (+ 12.6, r560) | r555 | — | `[S-1]` |
| 8.6 | 12.7 | r565 | `sm_{100,100a,101,101a}` | `[S-1]` |
| 8.7 | 12.8 | r570 | **`sm_{120,120a}` — Blackwell 2 first appears** | `[S-1]` `[S-2]` |
| 8.8 | 12.9 | r575 | `sm_{120,120f,120a,121,121f,121a}` — this host's toolkit | `[S-1]` `[M]` `docs/qa/2026-12-24-nvrtc-candidates.md:47` |
| 9.0 | 13.0 | r580 | `sm_{110,110f,110a}` | `[S-1]` |
| 9.1 | 13.1 | r590 | — (build-host's rejected toolkit) | `[S-1]` `[M]` |
| 9.2 | 13.2 | r595 | — | `[S-1]` |

Two consequences worth stating separately:

- **The 580 branch tops out at PTX ISA 9.0.** Every driver in this fleet is a
  580.x (`580.196.11`, `580.196.07`, nvdriver's reported `580.178.04`), so a
  CUDA 13.1-or-newer toolkit is out of bounds on all of them. That is exactly
  the recorded build-host failure `[M]`, and it is a property of the *userspace*,
  not of the kernel driver: swapping the kernel module to nvdriver cannot raise
  it `[I]` (02 §4).
- **`compute_120` needs a 12.8-or-newer toolkit** `[S-1]` `[S-2]`, independent of
  the driver, as item 27 recorded `[I]` `docs/research/nvdriver-ada.md:257`.
  This is Rule 1, not Rule 2.

---

## 4. Architecture → minimum toolkit (Rule 1 floor)

| Device arch | Cards in this repo | Minimum PTX ISA | Minimum toolkit | Status |
| --- | --- | --- | --- | --- |
| `sm_61` | GP102 `GTX 1080 Ti`, GP104 `GTX 1080` (dev host) | 5.0 | CUDA 8.0 | `[S-1]`; every toolkit the engine can load (12.x) clears it trivially |
| `sm_89` | AD10x, `RTX 4080 SUPER` (build-host), `RTX 4060` (nvdriver field run) | 7.8 | CUDA 11.8 | `[S-1]`; met by 12.4 `[M]` and 12.9 `[M]` |
| `sm_120` | GB20x, e.g. `RTX 5070 Ti`/`5060 Ti` (nvdriver field runs) | 8.7 | CUDA 12.8 | `[S-1]` `[S-2]`; **no run on this line** |

The engine cannot use a toolkit older than its own baseline anyway: the tree
documents CUDA 12.8 Update 1 NVRTC `[S1]`, and only 12.x-or-newer libraries are
ever discovered in practice. The floor column matters for the reverse case — an
architecture *newer* than the toolkit, which is how a `sm_120` card on a 12.4
host fails: at NVRTC, not at load.

---

## 5. Engine compatibility cells

Every combination this repo can name, with its evidence. "Green" means a
recorded real run, not an inference.

| # | Kernel driver | Userspace JIT | NVRTC | Arch | Result | Evidence |
| ---: | --- | --- | --- | --- | --- | --- |
| C1 | stock `580.196.07` | `580.196.07` | 12.4 | `sm_89` | **green** — `check-cuda` exit 0, `CUDA parity PASS (atol/rtol 1e-5)`, all deltas exactly 0 | `[M]` `docs/qa/2026-12-24-cuda-device-parity-build-host.md:22` |
| C2 | stock `580.196.07` | `580.196.07` | 13.1.1 (unversioned default) | `sm_89` | **red** — `CUDA_ERROR_UNSUPPORTED_PTX_VERSION` before the change; after candidate walking, the 12.4 PTX loads and C1's result is recovered | `[M]` `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md:15,28` |
| C3 | stock `580.196.11` | `580.196.11` | 12.9.86 | `sm_61` | **NOT_RUN** — the dev host's Pascal path has never executed its own `check-cuda` | `[I]` 02:19; blocker: no device work in an automated item (§7) |
| C4 | stock `580.196.11` | `580.196.11` | 12.9.86 | `sm_89`/`sm_120` | **NOT_RUN** — no such card on this host | `[I]` `docs/qa/automated-runs/2026-12-24-item-27.md:91` |
| C5 | any 580.x | same release | 13.0 (PTX 9.0) | any | **NOT_RUN** — `[S-1]` says the pair is legal; no run recorded on this line | `[S-1]`; blocker: no device |
| C6 | any 580.x | same release | 13.1+ (PTX 9.1+) | any | **red by construction** — driver branch < r590 | `[S-1]` + C2's measured analogue |
| C7 | nvdriver `580.178.04`/`580.196.07`/`595.112.07` | stock 580.x | 12.4 | `sm_89` | **NOT_RUN** — no host boots `nvidia_rs`; no nvdriver run exists on any device | `[I]` `README.md` alt-driver note; blocker: §7 |
| C8 | nvdriver | stock | 12.9 | `sm_61` | **NOT_RUN** — same blocker; Pascal CUDA on nvdriver is branch-scoped upstream | `[I]` 02:13 |
| C9 | any | any | 13.x only, in a discovered dir | any | **fail closed at load** — candidate found (a `libnvrtc.so.<N>` name is parsed for any N `[S11]`, test asserts `.so.13` `[S16]`), compiled, then rejected as C6 | `[I]` `src/nvrtc_compat.rs`; no run |
| C10 | any | any | 13.x only, under `/opt/cuda` | any | **fail closed at discovery** — `no libnvrtc candidate found; set RUSTILIO_NVRTC` | `[M]` `docs/qa/2026-12-24-nvrtc-candidates.md:38,62` |

Read C1/C2 as the only green cells on this line: Ada, stock driver, 12.4 PTX.
Everything else is either impossible by construction (C6) or unmeasured (C3-C5,
C7-C10) and is listed with its exact blocker rather than left implicit.

### One correction to the earlier research note

`docs/research/alternate-driver-support/02-cuda-path-compatibility.md:21` says a
"hypothetical 13-only install is not [found]". That is true of **cudarc's**
soname list, which the crate's `cuda-12080` feature fixes at the 12.x family
`[S2]` `[S31]` — but the engine no longer uses that list for NVRTC: the only
`is_culib_present()` call left is the *libcuda* presence test `[S3]`, and NVRTC
discovery is the engine's own, which parses `libnvrtc.so.<any integer>` `[S11]`
and is pinned by a unit test that asserts `.so.13` `[S16]`. So a 13-only toolkit
inside one of the five searched directories is found and tried (C9), and one
under `/opt/cuda` is not found at all (C10). Both fail closed; only the message
differs.

---

## 6. Kernel-driver cell: stock versus nvdriver

This is the axis the queue item exists for, and the only one where the engine's
own identity probe has a say.

| Property | Stock proprietary (580.x) | nvdriver | Source |
| --- | --- | --- | --- |
| Modules | `nvidia`, `nvidia_uvm`, `nvidia_modeset`, `nvidia_drm` | `nvidia_rs`, presenting `nvidia`/`nvidia_uvm` as shims when it owns major 195 | `[I]` 02:41, 02:199 |
| Banner | `NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11 …` | same prefix plus the literal `(nvdriver clean-room Rust)` | `[I]` `src/driver.rs:21` `[S18]` |
| Reported version | the shipped release (`580.196.11` here, `580.196.07` on build-host) | `driver_version`, default `580.178.04`; observed `580.196.07` and `595.112.07` | `[I]` `docs/research/alternate-driver-support/03-engine-integration-design.md:87` |
| Version the userspace sees | coupled: kernel module and `libcuda` ship together | negotiated per open; must be pinned to the installed userspace or `cuInit` can return 803 | `[I]` 02:314; `docs/research/alternate-driver-support/04-ci-runner-infra.md:377` |
| Lane pin | not applicable | preflight C4 requires the marker **and** the `580.` prefix; the workflow passes `DRIVER_PIN: "580."` | `[I]` `ops/ci/nvdriver-lane/preflight.sh:39,175`; `.github/workflows/cuda-nvdriver.yml:48` |
| PTX / JIT | stock `libcuda`, unchanged | stock `libcuda`, unchanged — nvdriver ships no PTX compiler | `[I]` 02:126-128 |
| NVRTC | stock userspace, unchanged | stock userspace, unchanged | `[I]` 02:127 |
| What the engine observes | `driver=proprietary (proc_version)` | `driver=nvdriver (proc_version)` | `[I]` `src/driver.rs:101` `[S19]` |
| What `RUSTILIO_CUDA_DRIVER` enforces | the *kind* only, never a version | same | `[M]` forced mismatch exits 1 before device init: `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md:35` |

Three conclusions follow, and they are the point of the matrix:

1. **A driver swap cannot fix a Rule 2 failure.** If the toolkit emits a PTX ISA
   the userspace JIT rejects, nvdriver changes nothing: the JIT is the same
   library `[I]`. It also cannot break one.
2. **A driver swap is the only thing that can fail Rule 3.** `803` is a
   version-negotiation fault introduced by the split between a stock userspace
   and a configurable kernel-module version. Mitigation is a pin
   (`driver_version=<exact userspace>`), not a code change; the engine cannot
   distinguish that failure from hardware, because it has no
   `cuDriverGetVersion` check `[I]` 02:324.
3. **The engine's identity probe is not a compatibility gate.** It asserts which
   kernel driver is present and refuses a mismatch when asked to `[M]`; it makes
   no claim about versions, so a "green" probe cell says nothing about C1-C10.

---

## 7. NOT_RUN register

Each row is a cell this matrix deliberately leaves open, with the exact blocker
and the smallest thing that would settle it. None of them may be closed by an
automated run.

| Cell | Status | Exact blocker | Smallest probe (owner-gated) |
| --- | --- | --- | --- |
| C3 `sm_61` engine path | **NOT_RUN** | The dev host's two Pascal cards have never run this engine's `check-cuda`; recorded as a first-ever experiment in 02:19. Device work is on the hard-stop list. | `check-cuda 0` under `timeout` on the dev host with the stock driver, owner present |
| C4 `sm_120` engine path | **NOT_RUN** | No Blackwell-2 card in this fleet; every GB20x row in item 27 comes from upstream field reports, and the primary-context question there is still open `[I]` `docs/research/nvdriver-ada.md:217` | H1/H2 on a named owner-scheduled guest |
| C5 580 + PTX 9.0 | **NOT_RUN** | Published table `[S-1]` says the pair is legal; nothing on this line has loaded a 9.0 module | Build against a CUDA 13.0 toolkit, run `check-cuda` on any supported card |
| C7/C8 nvdriver cells | **NOT_RUN** | No host boots `nvidia_rs`; the VFIO window is owner-scheduled (item 28 runbook), and the lane needs a pre-provisioned host | The `cuda-nvdriver` lane dispatch — queue item 39 — on a `gpu-nvdriver` runner |
| C9/C10 toolkit-mismatch messages | **NOT_RUN** | Reading source is not running it; no 13-only toolkit exists on any host here | Install a 13-only toolkit in a scratch root and run `nvrtc-candidates` |
| Rule 3 `803` on this engine | **NOT_RUN** | Requires loading nvdriver with a deliberately mismatched `driver_version` — a module load | Never as an automated item; an owner-scheduled bring-up with rollback |
| Driver 580.x point-release spread (`580.178.04` vs `580.196.07` vs `580.196.11`) | **NOT_RUN** | The table is branch-level; no run here distinguishes point releases inside r580 | Same probe as C1 on hosts pinned to each point release |

DevGate scanners are **NOT_RUN** in every run of this queue: `.devgate/` is absent
from this branch, as the queue rules allow.

---

## 8. How to read a future result

Given a run, fill the three rules in order and stop at the first failure; later
cells cannot be green if an earlier one is red.

1. Did the toolkit accept `--gpu-architecture=compute_XY` for the device's own
   XY? (§4) — if not, it is a toolkit problem, not a driver problem.
2. Did `cuModuleLoadData` accept the PTX? A `CUDA_ERROR_UNSUPPORTED_PTX_VERSION`
   here is Rule 2, and §3 says which toolkit generation to fall back to.
3. Did `cuInit`/`cuDevicePrimaryCtxRetain` succeed? An `803` is Rule 3, an
   `801`/`999`/`401` on an nvdriver host is the kernel-driver column of §6, and a
   `209` after a successful context is a load-for-this-device failure.
4. Only after 1-3: is the numerical result inside the 1e-5 gate? Exit status
   alone is not a result `[S1]`.

The single line the engine prints already carries three of the four inputs —
`device {n}: {name}, sm_{major}{minor}, driver={kind} ({source}), nvrtc={major}.{minor}`
`[S8]` — so a reported pass can be placed in this matrix without re-deriving it.
It does **not** carry `cuDriverGetVersion`; adding it is the diagnostic change
already recommended in 02:324 and is not made here.

---

## 9. Source ledger

Every citation, with the evidence label it earned. External links were fetched
read-only during this run; no model weights, firmware or driver packages were
downloaded.

| Id | Source | Label |
| --- | --- | --- |
| S1 | `README.md:29` — CUDA 12.8 Update 1 NVRTC; installed driver must support the emitted PTX ISA | [I] |
| S2 | `Cargo.toml:21` — cudarc `=0.19.10`, features include `cuda-12080` | [I] |
| S3 | `src/cuda.rs:45` — the only `is_culib_present()` call, and it is the libcuda one | [I] |
| S4 | `src/cuda.rs:54` — `CudaContext::new(device)` | [I] |
| S5 | `src/cuda.rs:56` — `ctx.compute_capability()` | [I] |
| S6 | `src/cuda.rs:59` — `format!("compute_{major}{minor}")` | [I] |
| S7 | `src/cuda.rs:66` — `compile_all` walk, first PTX the driver accepts wins | [I] |
| S8 | `src/cuda.rs:98` — the description line with driver and nvrtc version | [I] |
| S9 | `src/cuda.rs:22` — `compile_ada_ptx()` pins `compute_89` | [I] |
| S10 | `src/nvrtc_compat.rs:108` — the only two NVRTC options: `--gpu-architecture` and `--fmad=false` | [I] |
| S11 | `src/nvrtc_compat.rs:200` — `versioned()` parses `libnvrtc.so.<N>` for any N | [I] |
| S12 | `src/nvrtc_compat.rs:221` — the five discovery directories (no `/opt/cuda`) | [I] |
| S13 | `src/nvrtc_compat.rs:261` — `RUSTILIO_NVRTC` is unconditionally first | [I] |
| S14 | `src/nvrtc_compat.rs:295` — inventory touches no device and compiles nothing | [I] |
| S15 | `src/nvrtc_compat.rs:362` — `compile_all` fail-closed paths, including `no libnvrtc candidate found` | [I] |
| S16 | `src/nvrtc_compat.rs:411` — `parses_versioned_library_names`, asserts `.so.13` parses | [I] |
| S17 | `src/driver.rs:21` — `NVDRIVER_MARKER` | [I] |
| S18 | `src/driver.rs:156` — marker is tested before the shared `NVRM version:` prefix | [I] |
| S19 | `src/driver.rs:101` — `summary()` = `kind (source)` | [I] |
| S20 | `ops/ci/nvdriver-lane/preflight.sh:39` — default pin `580.` | [I] |
| S21 | `ops/ci/nvdriver-lane/preflight.sh:175` — C4 requires the clean-room marker | [I] |
| S22 | `.github/workflows/cuda-nvdriver.yml:48` — `DRIVER_PIN: "580."` | [I] |
| S23 | `docs/qa/2026-12-24-nvrtc-candidates.md:47` — host NVRTC 12.9 at `/opt/cuda/lib64/libnvrtc.so.12` | [M] |
| S24 | `docs/qa/2026-12-24-nvrtc-candidates.md:54` — that toolkit emits `.version 8.8` | [M] |
| S25 | `docs/qa/2026-12-24-nvrtc-candidates.md:93` — F3: `/opt/cuda` is not searched | [I] |
| S26 | `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md:15` — 580.196.07 rejects CUDA 13.1.1 PTX | [M] |
| S27 | `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md:28` — parity line after falling back to 12.4 | [M] |
| S28 | `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md:35` — forced driver mismatch exits before device init | [M] |
| S29 | `docs/qa/2026-12-24-cuda-device-parity-build-host.md:22` — `check_cuda_rc=0`, parity PASS on `sm_89` | [M] |
| S30 | `docs/research/alternate-driver-support/02-cuda-path-compatibility.md:41` — host facts: KM `580.196.11`, `libcuda.so.580.196.11`, initstate live | [M] |
| S31 | `docs/research/alternate-driver-support/02-cuda-path-compatibility.md:21` — host NVRTC 12.9.86; cudarc's list is 12.x | [M] |
| S32 | `docs/research/alternate-driver-support/02-cuda-path-compatibility.md:314` — `driver_version`, `strict_version_check`, 803 | [I] |
| S33 | `docs/research/alternate-driver-support/03-engine-integration-design.md:87` — nvdriver's reported version is configurable, default 580.178.04, observed 580.196.07 / 595.112.07 | [I] |
| S34 | `docs/research/alternate-driver-support/04-ci-runner-infra.md:84` — nvdriver runs unmodified userspace; 580.178.04 baseline; `driver_version` pins another 580.x | [I] |
| S35 | `docs/research/alternate-driver-support/04-ci-runner-infra.md:377` — `driver_version` must be the exact userspace version | [I] |
| S36 | `docs/research/nvdriver-ada.md:257` — `compute_120` needs NVRTC ≥ 12.8; nothing asserts a floor | [I] |
| S37 | `docs/ci.md:5` — build-host is a CPU node; the CUDA lane is separate | [I] |
| S-1 | NVIDIA, *PTX ISA* — "PTX ISA Version / CUDA Release / Supported Targets" table: `https://docs.nvidia.com/cuda/parallel-thread-execution/index.html` (§PTX ISA Version Notes) | [S] |
| S-2 | NVIDIA, *CUDA 12.8 Update 1 Release Notes* — "This release adds compiler support for the following Nvidia Blackwell GPU architectures: SM_120": `https://docs.nvidia.com/cuda/archive/12.8.1/cuda-toolkit-release-notes/index.html` | [S] |
| S-3 | NVIDIA, *CUDA Compatibility — Minor Version Compatibility* — "Applications that compile device code to PTX will not work on older drivers": `https://docs.nvidia.com/deploy/cuda-compatibility/minor-version-compatibility.html` | [S] |

---

## 10. Not claimed

No driver, module, firmware, service or device work of any kind; no
`check-cuda`, no CUDA context, no kernel launch, no `nvidia-smi`. No
compatibility claim for nvdriver on any card, and no promotion of any lane. No
support-matrix percentage is endorsed or recalculated. No cell is upgraded from
`NOT_RUN` on the strength of a published table: `[S]` rows state what is legal,
`[M]` rows state what happened, and where they differ this document says so. No
change to `main`, `research/alternate-driver-support`, or any other worktree.
