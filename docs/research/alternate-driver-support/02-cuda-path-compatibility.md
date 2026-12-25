# CUDA path compatibility with nvdriver

**Date:** 2026-12-23
**Scope:** research only. No GPU work, no kernel module load, no driver state touched. Engine tree read at `7e0de4e` (branch `research/alternate-driver-support`); nvdriver read at `1980a8461009e68ff6e8e3c843c07d84080b7af6` (`1980a84`, 2026-12-24).
**Question:** if this host replaced the proprietary `nvidia.ko` with nvdriver's `nvidia_rs.ko`, would the engine's CUDA fixture path still work — and what exactly would have to be true for it to work?

**Revision 2026-12-25 (GAP-DOC-02).** Re-derived against shipped HEAD `cce13f5`, not the research branch: the snapshot was written at `7e0de4e` and two NVRTC statements no longer describe the code. The 13-only miss claim in section 1 and the failure-ordering paragraph in section 6 are corrected below with HEAD citations; section 6's cudarc presence list is kept as the branch-era premise it was. C10 in `03-engine-integration-design.md` is a policy constraint (do not claim driver support), not a path behaviour, and stands unchanged; the `driver-matrix.md` C10/S12 cells are branch-only artifacts with no file in this repository and are superseded by HEAD discovery (see the `research` snapshot note and the GAP-DOC-02 status line).

Evidence tags used throughout: **[inspected]** = read in the cited file at the cited line; **[measured]** = observed on this host by a read-only command in this pass; **[inferred]** = follows from inspected facts plus general CUDA semantics, not directly demonstrated; **[unverified]** = plausible but nothing in the sources or on this host establishes it.

---

## 1. Bottom line

**Plausibly compatible, at low API risk and high bring-up risk.** The engine's CUDA surface is small, old-fashioned and unusually forgiving: one primary context per process, one non-blocking stream, `cuMemAlloc`/`cuMemAllocAsync`-class allocations under 300 KB, `cuModuleLoadData` from NVRTC PTX, three `cuLaunchKernel` calls, and `cuStreamSynchronize`. It uses no unified memory, no CUDA Graphs, no IPC, no peer access, no streams beyond one, no cooperative launch, no cuBLAS/cuDNN, and never calls NVML. Every one of those primitives is already exercised on nvdriver silicon on Pascal in nvdriver's own field reports: a GP104 cell ran `cuda_basic.py` with 0 missing steps and 0 status mismatches against the stock `580.196.11` replay [inspected: `docs/FIELD-REPORT-gtx-1080-gp104.md:128-142`], and two Tesla P40 (GP102) produced CUDA results "bit-exact, same digest as stock" [inspected: `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:75-85`].

The risk is not in the API breadth. It is in three places:

1. **Pascal CUDA on nvdriver `master` is not uniformly working, and the engine's two GPUs are not the exact boards in the strongest reports.** `docs/GPU_SUPPORT_MATRIX.md:73` states that on `master` (`2294243b`) a GTX 1060 3GB (GP106) reaches `nvidia-smi` but **CUDA context creation fails with error 999**. The GP104 cell report is explicitly written against a feature branch (`aaeb3499`, 107 commits ahead / 634 behind master) [inspected: `docs/FIELD-REPORT-gtx-1080-gp104.md:4`], and the dual-GP102 report is against PR #545 head `fd1cabd4`, "**not** a report on `master`" [inspected: `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:5`]. So "Pascal CUDA works" is true on specific branches and specific boards (P40, GTX 1070/1070 Ti, the GP104 cell on a branch), and false or unknown on `master` for at least GP106. Whether `1980a84` creates a CUDA context on **GP102 (the GP102 cell)** and **GP104 (the GP104 cell, `[pci-id-1]`)** is **[unverified]** and is the single largest unknown. Note that `0x1b80` is specifically called out as excluded from some Pascal paths: `pascal_cold_post_unverified` refuses the GP104 cell's cold POST by name [inspected: `docs/MODULE_PARAMETERS.md:30`], and `gp104_runtime_vram()` accepts only Tesla P4 / GTX 1070 [inspected: `docs/FIELD-REPORT-gtx-1080-gp104.md:124`].

2. **The engine has never exercised its own Pascal path, on any driver.** Every recorded CUDA evidence line in the repo is Ada: NVRTC 12.8 compiled the embedded source to PTX 8.7 for `compute_89`, and `ptxas` assembled it for `sm_89` [inspected: `README.md:44`, `docs/qa/2026-12-22-resident-activations.md:10`]. The device gate has only ever run far enough to hit a missing driver library and exit 1 [inspected: `docs/qa/2026-12-22-smollm2-cpu.md:7`]. At runtime `src/cuda.rs:61` and `:105` build `compute_{major}{minor}`, i.e. `compute_61` on both of this host's cards — a code path with **zero** recorded compile, JIT, launch or numeric results. The first `check-cuda` on this host is therefore a first-ever experiment even before nvdriver enters the picture. That is good news for the alternate-driver question (nothing about the engine's current evidence depends on nvdriver) and bad news for scheduling (two unknowns get tested at once unless the proprietary baseline is captured first).

3. **Toolchain and discovery drift.** The acceptance text pins "CUDA 12.8 Update 1 NVRTC" [inspected: `README.md:31`], but this host's NVRTC is **12.9.86** (`/opt/cuda/lib64/libnvrtc.so.12` → `libnvrtc.so.12.9.86`, `libnvrtc-builtins.so.12.9`) **[measured]**, while `nvidia-smi`'s "CUDA 13.0" is the driver's *maximum supported* version, not the toolkit. cudarc 0.19.10 was built with the `cuda-12080` feature, so cudarc's own loader only ever looks for `*.so.12`-family names [inspected: cudarc `src/lib.rs:204-242`]. That premise no longer describes shipped HEAD: the engine replaced cudarc's NVRTC presence check with its own discovery, which seeds `/usr/local/cuda` and `/opt/cuda`, adds every `cuda`/`cuda-*` tree under `/usr/local` and `/opt`, the multiarch library directories and `LD_LIBRARY_PATH`, and probes the loader for `libnvrtc.so.13` first, then `.12`, `.11`, `.1` and the unversioned name [inspected: `src/nvrtc_compat/discovery.rs:102-185`]. A 13-only install is therefore found and tried, candidates are ordered newest generation first [inspected: `src/nvrtc_compat/discovery.rs:68-87`], and the run fails closed only when no candidate compiles the kernel source [inspected: `src/driver/preflight.rs:153-173`]. Separately, stock `libcuda.so` gates on sysfs state (`/sys/module/nvidia/initstate == "live"`, `/sys/module/nvidia_uvm/initstate`) and aborts `cuInit` with 999 when the probe fails [inspected: `docs/INSTALL.md:375`, `docs/INSTALL.md:397`]. On this host both read `live` under the proprietary driver **[measured]**; under nvdriver they are shims that exist only when `nvidia_rs` owns the major-195 nodes or a mount namespace presents them [inspected: `docs/INSTALL.md:375-386`].

**Verdict per layer:** userspace calls — compatible, ordinary, already proven on Pascal silicon. PTX/JIT — compatible by construction (JIT is stock `libcuda`, not the kernel module) but the compute_61 artifact is unproven. Kernel services — the actual variable, board- and branch-specific.

---

## 2. Method and sources

Read in full or in the cited ranges:

| Source | What it establishes |
| --- | --- |
| `src/cuda.rs` (365 lines) | complete engine CUDA surface |
| `cuda/matvec.cu` (25 lines) | the only device code |
| `src/pipeline.rs`, `src/lib.rs`, `src/main.rs` | contracts, error type, CLI gates |
| `Cargo.toml:21`, `Cargo.lock:268-271` | cudarc `=0.19.10`, features `std, driver, nvrtc, dynamic-loading, cuda-12080` |
| `README.md:29-52`, `docs/architecture.md:17`, `docs/parity/strata-v0.2.38.md:20` (DEV-01), `docs/qa/*` | what the project claims and explicitly does not claim |
| cudarc 0.19.10 registry source | exact symbols behind each API |
| nvdriver `README.md`, `docs/GPU_SUPPORT_MATRIX.md`, `docs/INSTALL.md`, `docs/MODULE_PARAMETERS.md`, `docs/MEMORY_ACCOUNTING.md`, `docs/RMAPI_CLIENT_ABI.md`, `docs/PERFORMANCE.md`, `docs/INFERENCE_MEMORY.md`, `docs/KERNEL_COMPAT.md`, `docs/pascal-validation-2026-12-03/README.md`, field reports for GP104, dual GP102, GB203, TU117, TU106 | driver scope, Pascal status, failure codes, memory deltas |

Host facts used (all read-only): proprietary kernel module `580.196.11` (`/proc/driver/nvidia/version`) **[measured]**; `/sys/module/nvidia{, _uvm}/initstate` = `live` **[measured]**; `/dev/nvidia0`, `/dev/nvidia1`, `/dev/nvidiactl`, `/dev/nvidia-uvm` present with stock majors 195/235 **[measured]**; `libcuda.so` → `libcuda.so.1` → `libcuda.so.580.196.11` in `/usr/lib` **[measured]**; kernel `[host-kernel]`; GPUs GP102 (CC 6.1) and GP104 (CC 6.1) as given.

What this pass did **not** do: run `check-cuda`, run `compile-ptx`, run NVRTC or `ptxas`, call `nvidia-smi`, load/unload any module, or execute any nvdriver tooling. Anything that requires a device is therefore labelled as a proposed test, not a result.

---

## 3. Exact call inventory

The engine's entire cudarc surface is its import list — `src/cuda.rs:5-8`:

```rust
use cudarc::{
    driver::{CudaContext, CudaFunction, CudaSlice, CudaStream, LaunchConfig, PushKernelArg},
    nvrtc::{CompileOptions, Ptx, compile_ptx_with_opts},
};
```

Plus two `sys` entry points reached by full path: `cudarc::nvrtc::sys::is_culib_present()` (`src/cuda.rs:20`) and `cudarc::driver::sys::is_culib_present()` (`src/cuda.rs:58`). Nothing else in cudarc is touched — no `unified_memory`, no `graph`, no `external_memory`, no `profile`, no runtime API, no cuBLAS.

### 3A. Library discovery and compilation

| cudarc API | Underlying symbol | Engine site | Owner | nvdriver implication | How to test |
| --- | --- | --- | --- | --- | --- |
| `nvrtc::sys::is_culib_present` | `dlopen` over `libnvrtc.so`, `.so.12`, `.so.11`, … candidates | `src/cuda.rs:20` | **stock userspace** (NVRTC) | none — nvdriver never sees it | `ldd`/`strace -e openat` shows which soname loads |
| `compile_ptx_with_opts` | `nvrtcCreateProgram`, `nvrtcCompileProgram`, `nvrtcGetProgramLog`, `nvrtcGetPTXSize`, `nvrtcGetPTX`, `nvrtcDestroyProgram` | `src/cuda.rs:23-31` | **stock userspace** | none | `compile-ptx` exits 0 and emits PTX |
| `CompileOptions{fmad:false}` | `--fmad=false` appended | `src/cuda.rs:26`; cudarc `nvrtc/safe.rs:260-262` | stock userspace | none | inspect emitted PTX for `mul.f32`+`add.f32` vs `fma.rn.f32` |
| `options: ["--gpu-architecture=…"]` | same flag to NVRTC | `src/cuda.rs:27`; `nvrtc/safe.rs:276-282` | stock userspace | none | compile for `compute_61` and `compute_89` |
| `Ptx::to_src` | pure Rust string conversion | `src/cuda.rs:41`; `nvrtc/safe.rs:41-55` | — | none | `compile-ptx | head` |
| `driver::sys::is_culib_present` | `dlopen` over `libcuda.so`, `libcuda.so.1`, … | `src/cuda.rs:58` | **stock userspace** (libcuda) but its answer depends on the kernel module's device nodes | file present ≠ device usable | run with `LD_DEBUG=libs` or `strace` |

Library candidate order is fixed by cudarc and matters: `libcuda.so` is tried **first**, `libcuda.so.1` **last** [inspected: cudarc `src/lib.rs:218-241`]. On this host `/usr/lib/libcuda.so` is a symlink to the real driver **[measured]**, so the order is harmless. On a host where the CUDA toolkit's `stubs/` directory is on `LD_LIBRARY_PATH`, the *stub* `libcuda.so` wins, `is_culib_present()` returns true, and the first real call fails with the stub-library error — which is exactly why `README.md:31` says "Avoid Toolkit stub driver libraries."

### 3B. Context and device

| cudarc API | Symbol | Site | Owner | nvdriver implication | Test |
| --- | --- | --- | --- | --- | --- |
| `CudaContext::new(device)` | `cuInit(0)`, `cuDeviceGet`, `cuDevicePrimaryCtxRetain`, `cuDeviceGetAttribute(115)`, `cuCtxSetCurrent` | `src/cuda.rs:61`; cudarc `driver/safe/core.rs:74-96`, `result.rs:88-90,109-115,459` | **kernel module** (context, device) | the historically fragile step: 999/801/401 on Pascal branches | `check-cuda 0` up to the first printed line |
| `ctx.name()` | `cuDeviceGetName` | `src/cuda.rs:62`; `result.rs:161` | kernel module | board name must match the card you think you opened | compare against `lspci` |
| `ctx.compute_capability()` | `cuDeviceGetAttribute(75)`, `(76)` | `src/cuda.rs:63-65`; `result.rs:150`; constants `sys/mod.rs:1199-1200` | kernel module | must return (6,1) on both cards | assert printed `sm_61` |
| `ctx.new_stream()` | `cuStreamCreate(NON_BLOCKING)`, plus `cuCtxSynchronize` on first stream | `src/cuda.rs:76`; `core.rs:726-741`; `result.rs:678` | kernel module | stream creation + one context sync | descriptor line, then a launch |

`CudaContext::new` also queries `CU_DEVICE_ATTRIBUTE_MEMORY_POOLS_SUPPORTED` (attribute 115) and stores the answer in `has_async_alloc` [inspected: `core.rs:78-84`; constant at `sys/mod.rs:1239`]. **Every later allocation and free branches on that one attribute.** This is the most under-appreciated driver dependency in the whole path, and it is invisible in the engine source.

### 3C. Module, function, launch

| cudarc API | Symbol | Site | Owner | nvdriver implication | Test |
| --- | --- | --- | --- | --- | --- |
| `ctx.load_module(ptx)` | `cuModuleLoadData` with a NUL-terminated PTX image | `src/cuda.rs:67`; `core.rs:2266-2279`; `result.rs:1167` | **stock userspace JIT** + kernel module to hold the module/context | if JIT is in libcuda, nvdriver only supplies the context; a failure here is usually a context or SASS-load failure | error text distinguishes `INVALID_IMAGE`/`INVALID_PTX`/`NO_BINARY_FOR_GPU` |
| `module.load_function(name)` ×3 | `cuModuleGetFunction` | `src/cuda.rs:68-75`; `result.rs:1183` | kernel module | symbol lookup in the loaded image | names must resolve: `matvec_f32`, `relu_f32`, `add_input_f32` |
| `stream.launch_builder(&f).arg(..).launch(cfg)` | `cuLaunchKernel(f, gx,1,1, 128,1,1, 0, stream, params, null)` | `src/cuda.rs:139-147` and `169-178`; `launch.rs:208-236`; `result.rs:1333` | **kernel module** (GPFIFO submit, GR context) | the real proof of compute bring-up | kernel result vs CPU |
| `LaunchConfig` 128×1×1, grid `ceil(n/128)` | — | `src/cuda.rs:183-189` | — | well inside Pascal limits | arithmetic check |

### 3D. Memory, copies, events, sync

| cudarc API | Symbol(s) | Site | Owner | nvdriver implication | Test |
| --- | --- | --- | --- | --- | --- |
| `stream.alloc_zeros::<f32>(n)` | `cuMemAlloc_v2` **or** `cuMemAllocAsync`, then `cuMemsetD8Async`, plus 2× `cuEventCreate` | `src/cuda.rs:102-105`, `280-283`; `core.rs:1623-1660`; `result.rs:831,843,975` | kernel module | `cuMemAllocAsync` only if attribute 115 = 1 | allocate 257^2 f32 and free |
| `stream.clone_htod(&[f32])` | `cuMemAlloc` path + `cuMemcpyHtoDAsync_v2` | `src/cuda.rs:106-109`, `246`; `result.rs:1010` | kernel module (DMA, pinning) | pageable H2D staged through libcuda's pinned buffer | 17-float upload |
| `stream.memcpy_htod` | `cuMemcpyHtoDAsync_v2` | `src/cuda.rs:310`; `result.rs:1010` | kernel module | same | workspace input write |
| `stream.memcpy_dtoh` | `cuMemcpyDtoHAsync_v2` | `src/cuda.rs:113-115`, `337`; `result.rs:1048` | kernel module | same | 257-float readback |
| `stream.synchronize` | `cuStreamSynchronize` | `src/cuda.rs:116-118`, `248`, `356`; `result.rs:730` | kernel module | wake path on blocking sync; nvdriver's prompt-wake parameter is documented for GA10x/GV100 only [inspected: `docs/MODULE_PARAMETERS.md:48`] | wall-clock per sync |
| slice drop | `cuStreamSynchronize` + `cuMemFree_v2`, **or** `cuMemFreeAsync` | `core.rs:855-874`; `result.rs:937,947` | kernel module | free path follows attribute 115 | valgrind-free run, VRAM returns to baseline |
| event waits/records | `cuEventCreate`, `cuStreamWaitEvent`, `cuEventRecord` | implicit in every `device_ptr`/`device_ptr_mut` (`core.rs:1253-1290`) and in `CudaSlice::drop` | kernel module | two events per allocation; every copy/launch introduces waits | event count in an strace/API trace |

Two consequences follow from 3D and are easy to miss:

- **Allocation count is not small.** `alloc_zeros` creates *two* CUDA events per buffer because event tracking is on by default [inspected: `core.rs:1640-1652`]. A 257-wide residual pipeline allocates 3 activation buffers per workspace (`src/cuda.rs:284-289`) and `check-cuda` starts two workspaces (`src/main.rs:56`), so six buffers → twelve events, before the standalone matvec helper and the four fixtures allocate their own. None of this is heavy, but it means an nvdriver event bug would surface as a *launch-ordering* failure, not an event failure.
- **Free-on-drop can misattribute errors.** `CudaSlice::drop` calls `ctx.record_err(...)`, which stores the first error in an atomic slot; the *next* `bind_to_thread()`/`check_err()` returns it [inspected: `core.rs:502-529`, `855-874`]. A failed `cuMemFree_v2` at end of scope therefore reappears as the next call's error with the next stage's label from `cuda_error()` (`src/cuda.rs:14-16`). Under a driver with partial free support this would read as "stream creation failed" or "output allocation failed" — a diagnostics trap worth remembering.

---

## 4. Driver-versus-userspace split, and the misconceptions worth killing

nvdriver is "a drop-in replacement for NVIDIA's proprietary **kernel driver** that runs the **unmodified NVIDIA userspace**: `libcuda.so`, `nvidia-smi`/NVML, NVENC/NVDEC, Vulkan/OpenGL, PyTorch, cuDNN, NCCL and `llama.cpp`" [inspected: `README.md:9-11`]. That sentence is the whole architecture, and it settles most of the compatibility question.

What `nvidia_rs.ko` owns:

- PCI function binding, BAR mapping, DMA/IOMMU setup, interrupts.
- Device enumeration and the per-file "GPU session" (first open runs bring-up) [inspected: `docs/RMAPI_CLIENT_ABI.md:67-94`].
- The RM escape surface: `RM_ALLOC`, `RM_ALLOC_MEMORY`, `RM_MAP_MEMORY`, `RM_CONTROL`, `RM_GET_EVENT_DATA`, etc. [inspected: `docs/RMAPI_CLIENT_ABI.md:40-65`].
- UVM (its own, or a bridge to stock `nvidia-uvm.ko`), channel/runlist setup, GR context creation, GPFIFO submission, semaphores/events, fault handling.
- VRAM accounting and the driver-internal reserve [inspected: `docs/MEMORY_ACCOUNTING.md`].

What stays stock NVIDIA userspace and is therefore *unchanged* by the swap:

- **`libcuda.so` itself**, including the PTX JIT compiler. `cuModuleLoadData` handing over PTX is resolved inside libcuda, which compiles PTX→SASS and then asks the kernel driver to create the context/module and load the code. The nvdriver tree contains no PTX compiler: the only `cubin` it ships is a test fixture (`src/nvidia/src/compute/native_hello_sm70.json`) [inspected by grep over `src/` and `kernel-open/`].
- **NVRTC**, a pure userspace library that emits PTX text and never talks to a device. The engine's NVRTC step would produce byte-identical PTX under either kernel driver.
- **NVML / `nvidia-smi`**, which is `libnvidia-ml.so` issuing ioctls. Its answers come from the kernel module, but its code is stock.

Four misconceptions to retire explicitly:

1. **"nvdriver needs to implement PTX JIT for the engine to work."** False. The JIT is in libcuda. What nvdriver must implement is the *output* of the JIT: creating a GR context, uploading SASS, and executing it. That is exactly what nvdriver's CUDA column measures, and it is why the docs never mention PTX when describing driver work.
2. **"The README's driver requirement for the emitted PTX ISA is a requirement on nvdriver."** No. `README.md:31` says the installed driver must support the emitted PTX ISA. That is a statement about `libcuda`'s JIT version, which under nvdriver is still the stock `580.196.11` library. Swapping the kernel module cannot lower the maximum PTX ISA the JIT accepts.
3. **"CUDA support in the matrix means nvdriver links against CUDA."** No. It means the kernel services that libcuda and the CUDA runtime depend on — contexts, memory, channels, launches, events, UVM — work well enough for the parity suite. `docs/INFERENCE_MEMORY.md:28` is blunt about the limit: inference with `nvidia_rs.ko` remains `NOT_RUN` for the workloads in that document.
4. **"`nvidia-smi` working proves CUDA works."** Repeatedly contradicted. The GTX 1060 report has `nvidia-smi` and `cuDeviceTotalMem` succeeding while `cuDevicePrimaryCtxRetain` returns 999 [inspected: `docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md:4,63`]. The bring-up guide goes further and says *not* to verify with `nvidia-smi` or `cuInit` at all in the no-major-195 configuration, because both fail on a healthy bring-up [inspected: `docs/GPU_BRINGUP_GUIDE.md:303-307`].

One more asymmetry matters for this engine specifically: **the engine never calls NVML.** Compatibility cannot be judged from `nvidia-smi` output at all. The only valid signal is the engine's own `CUDA parity PASS` line (`src/main.rs:176`).

---

## 5. PTX and architecture

### How compute_61 is chosen

`Cuda::new` reads the device's compute capability and formats `compute_{major}{minor}` (`src/cuda.rs:63-66`). On both host GPUs that is `compute_61` **[inferred from the stated GP102/GP104 CC 6.1; the attribute itself was not queried in this pass]**. The Ada `compute_89` string exists only in `compile_ada_ptx()` (`src/cuda.rs:40-42`), reachable solely from the `compile-ptx` CLI command (`src/main.rs:331-341`). So:

- `check-cuda` on this host → `--gpu-architecture=compute_61`.
- `compile-ptx` on any host → `--gpu-architecture=compute_89`.

There is no `-arch=sm_61` (SASS) path at runtime; `ptxas` is only used in the documented offline reproducibility recipe [inspected: `README.md:47-52`], not by the binary.

### What NVRTC emits

`CompileOptions` sets exactly two things: `fmad: Some(false)` and one raw option `--gpu-architecture=compute_61`; everything else is `Default` [inspected: `src/cuda.rs:25-30`]. cudarc serializes `fmad` as `--fmad=false` and appends the raw options verbatim [inspected: `nvrtc/safe.rs:245-285`]. No `--ptx-version` is passed, so the PTX ISA version is whatever NVRTC's default is for the toolkit.

- With NVRTC 12.8 the project recorded PTX ISA **8.7** [inspected: `README.md:44`; `docs/qa/2026-12-22-resident-activations.md:10`].
- With this host's NVRTC **12.9.86** the default is expected to be one step higher (PTX ISA 8.8) **[inferred; not compiled in this pass]**. The `.target` directive will still be `sm_61`.

This is a documentation drift, not a compatibility defect: driver 580's JIT accepts a higher ISA than 12.8 emits, so 12.8 or 12.9 both work. But the repo's "PTX 8.7" claim is only true for the 12.8 toolchain, and any future evidence line should record the NVRTC version alongside the ISA.

### `fmad=false` is a numerical contract, not a performance knob

The CPU oracle sums `w*x` with no contraction (`src/lib.rs:154-161`) and the device kernel is written as `accum += weights[...] * input[col]` (`cuda/matvec.cu:9-11`). Disabling FMA contraction keeps the device doing one rounded multiply and one rounded add per term in the same order, which is what makes the 1e-5 parity gate (`src/main.rs:89-90`) easy to satisfy on any architecture. If someone later "optimizes" this to `fmaf`, Pascal will still run it but the numerics change; that is a separate decision from driver choice.

### Can Pascal run the embedded kernels?

**[inspected]** `cuda/matvec.cu` in full: three `extern "C" __global__` functions using `float`, `unsigned int`, `unsigned long long` index math, `fmaxf`, global loads and stores, and a bounded `for` loop. No shared memory, no atomics, no warp intrinsics (`__shfl*`, `__ballot`), no `double`, no `half`, no `__ldg`, no textures, no `printf`, no dynamic parallelism, no cooperative groups, no tensor-core or `wmma` types, no architecture-specific inline PTX. Launch geometry is 128 threads/block with a 1-D grid of `ceil(n/128)` blocks and zero shared memory (`src/cuda.rs:183-189`).

Nothing here requires more than `sm_50`-class hardware. Both host cards are `sm_61`, which is strictly above that. The only Pascal-specific hazards in principle — a 2^31−1 grid-x limit, 1024-thread blocks, 48 KB default shared memory, no independent thread scheduling — are not approached: the largest grid in `check-cuda` is `ceil(257/128) = 3` blocks. **[inferred]** from the kernel text and launch constants; not executed.

### Driver JIT support

`load_module` matches on `PtxKind::Image` (the NVRTC output) and passes `image.as_ptr()` to `cuModuleLoadData` [inspected: `core.rs:2272-2279`]. That is the classic JIT entry point: libcuda compiles the PTX for the *actual* device. Because both GPUs are sm_61 and the PTX targets compute_61, one compiled artifact is valid for both — a small but real convenience for the two-GPU case: the engine recompiles anyway per `Cuda::new`, but the bytes would be identical.

What the kernel module must then provide is a GR context able to accept JIT-produced SASS. The nvdriver evidence that this works on Pascal exists but is branch-scoped, as noted in Sec.1. The relevant failure signatures if it does not: `CUDA_ERROR_INVALID_IMAGE` (200) for a malformed image, `CUDA_ERROR_NO_BINARY_FOR_GPU` (209) if the JIT produced nothing usable for the device, `CUDA_ERROR_INVALID_CONTEXT` (201) or `ILLEGAL_STATE` (401) if the context itself is bad. nvdriver's own Pascal diagnostics recorded 401 at `cuDevicePrimaryCtxRetain` on a P100 in December [inspected: `docs/pascal-validation-2026-12-03/README.md:57`] and 801 later in the same series [inspected: `:47`], which is the shape of failure to expect if the board is not supported at this commit.

---

## 6. NVRTC availability and discovery

### The presence check

`is_culib_present()` is cudarc's cheap "can I dlopen any plausible soname" test. For NVRTC it iterates the candidate list built from `lib_name = "nvrtc"` [inspected: `nvrtc/sys/mod.rs:529-538`, `src/lib.rs:204-242`]. With the crate built under `cuda-12080`, `major=12`, `minor=8`, so the list is:

`libnvrtc.so`, `libnvrtc64.so`, `libnvrtc64_12.so`, `libnvrtc64_128.so`, `libnvrtc64_128_0.so`, `libnvrtc64_120_8.so`, `libnvrtc64_10.so`, `libnvrtc64_11.so`, `libnvrtc64_12.so` (duplicate), `libnvrtc64_120_0.so`, `libnvrtc64_9.so`, `libnvrtc.so.12`, `libnvrtc.so.11`, `libnvrtc.so.10`, `libnvrtc.so.9`, `libnvrtc.so.1`.

**[measured]** this host resolves `libnvrtc.so` and `libnvrtc.so.12` to `/opt/cuda/lib64/libnvrtc.so.12` → `libnvrtc.so.12.9.86`. At HEAD the order is the engine's own: a set `RUSTILIO_NVRTC` pin runs alone and never falls back, otherwise discovered candidates are tried newest generation first [inspected: `src/nvrtc_compat/discovery.rs:68-87`, `src/driver/preflight.rs:140-173`]. Each candidate is opened and queried with `nvrtcVersion` before compiling [inspected: `src/nvrtc_compat/mod.rs:59-76`], and the version of the library that produced the accepted PTX is carried forward [inspected: `src/cuda.rs:117`], so the actual version is recorded, not assumed.

### The failure the engine is designed to catch

At HEAD two staged messages cover this: with no candidate found at all the preflight errors `CUDA NVRTC: no libnvrtc candidate found; set RUSTILIO_NVRTC`; when candidates exist but none compiles the kernel source it reports `CUDA NVRTC: no candidate toolkit compiled the kernel source` followed by each path and its blocker [inspected: `src/driver/preflight.rs:153-173`]. The selection is dispatch-free and runs before any context is created — before the pin or multi-toolkit arms in `compile_ada_ptx` [inspected: `src/cuda.rs:33-40`] and before `CudaContext::new` in `Cuda::new` [inspected: `src/cuda.rs:94-105`] — so "no NVRTC" is reported without a device, and no context is created to release.

### `libcuda.so` vs `libcuda.so.1`, stubs, and search order

- cudarc tries the **unversioned** `libcuda.so` first and the **soname** `libcuda.so.1` last [inspected: `src/lib.rs:218-241`]. The unversioned name is the *development* symlink. On this host it exists and points at the real driver **[measured]**; on a minimal runtime-only install it may not exist at all, in which case `.so.1` is found. At HEAD the exported interposer makes the order moot for `libcuda`: an unversioned `libcuda.so` lookup is redirected to `libcuda.so.1` before the loader sees it, and every other name forwards unchanged [inspected: `src/cuda_soname.rs:87-116`].
- The toolkit's `stubs/libcuda.so` is a link-time shim that returns `CUDA_ERROR_STUB_LIBRARY` for real calls. It is **not** in this host's `ldconfig` cache **[measured: `ldconfig -p` lists only `/usr/lib/libcuda.so*`]**, and `/opt/cuda/lib64/stubs` is not on the default search path. It becomes dangerous only if a user exports `LD_LIBRARY_PATH=/opt/cuda/lib64/stubs`, which is a documented habit for building CUDA samples.
- `/usr/local/cuda/compat` — the driver-compatibility shim directory shipped by recent toolkits — does not exist here; the toolkit lives at `/opt/cuda` (Arch layout) **[measured]**. The engine has no logic for it, and needs none: if the compat `libcuda.so.1` were needed it would have to be injected via `LD_LIBRARY_PATH` by the operator.
- `NVIDIA_DRIVER_CAPABILITIES` is a **container-runtime** variable honoured by the NVIDIA Container Toolkit, not by `libcuda`. In a container, `compute` and `utility` must be enabled for CUDA + NVML; `video`/`graphics` are irrelevant here. nvdriver's CDI refresh hook adds a `/dev/char` mount so NVML can resolve nvdriver nodes inside containers [inspected: `docs/INSTALL.md:407-410`], which is the analogous concern on the nvdriver side.
- Under nvdriver in the *no-major-195* configuration, `libcuda` opens `/dev/nvidiactl` and `/dev/nvidia0`, which exist only inside the namespace provided by `tools/rmapi_namespace_launcher.py` [inspected: `docs/cmp50hx-bar1-64m-confirm-v1-2026-12-22-1032.md:49`]. The engine has no notion of namespaces; running `check-cuda` under nvdriver therefore requires either the major-195 ownership mode (`compat_chardev_major=1` / `AUTOLOAD=1`) or launching the binary through that wrapper. This is a deployment constraint, not a code change.

### What the engine does not do

At HEAD the engine does query `nvrtcVersion` for each candidate (section 6) and exports its own `dlopen` interposer, which rewrites only the unversioned `libcuda.so` to `libcuda.so.1` and forwards every other name [inspected: `src/cuda_soname.rs:87-116`]. It still makes no `cuDriverGetVersion` check, has no fallback from NVRTC to precompiled PTX/cubin and no caching of compiled PTX; every `Cuda::new` recompiles the kernel (`src/cuda.rs:113-116`). All of that is good for a fail-closed test harness and bad for start-up latency; on nvdriver, where a cold `cuInit` can take seconds to tens of seconds [inspected: `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:85`; `docs/PERFORMANCE.md:44-50`], the millisecond-scale NVRTC compile is noise.

---

## 7. Context, memory, streams, launches, sync

### 7.1 Context: primary, not explicit

`CudaContext::new(ordinal)` does `cuInit(0)`, `cuDeviceGet(ordinal)`, `cuDevicePrimaryCtxRetain`, then `cuCtxSetCurrent` [inspected: `core.rs:74-96`]. It deliberately does **not** call `cuCtxCreate`. On drop it releases the primary context with `cuDevicePrimaryCtxRelease_v2` [inspected: `core.rs:48-60`; `result.rs:459,471`].

Why this matters under nvdriver:

- Primary-context retain is the exact call that returned 999 on GP106 `master` [inspected: `docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md:4,63`] and 401/801 on P100 diagnostics [inspected: `docs/pascal-validation-2026-12-03/README.md:47,57`]. If anything in the engine's path fails first on this host, it will be this line.
- A primary context is shared by all users of the device in the process, and its state persists after the engine drops it if another component retains it. Stock `libcuda`'s own readiness probes and `nvidia-modprobe` interactions happen *inside* `cuInit`, before the engine's first explicit error can be attributed.
- Accel-visible symptom of a context problem: `CUDA_ERROR_INVALID_CONTEXT` (201), `CUDA_ERROR_ILLEGAL_STATE` (401), or the generic 999. None is distinguished by the engine beyond the string in `Error::Backend`.

`bind_to_thread` is called before almost every operation (`core.rs:350-360`), so a context that is valid but not current is self-healing; the engine is single-threaded anyway.

### 7.2 Memory: which allocator runs depends on attribute 115

This is the most important finding in this section. cudarc picks the allocation family once, in `CudaContext::new`, from `CU_DEVICE_ATTRIBUTE_MEMORY_POOLS_SUPPORTED`:

```rust
let memory_pools_supported = result::device::get_attribute(cu_device, /*115*/)?;
has_async_alloc = memory_pools_supported > 0;
```

[inspected: `core.rs:78-84`; constant `sys/mod.rs:1239`]

Then:

- `has_async_alloc == true` → `cuMemAllocAsync(stream)` and `cuMemFreeAsync(stream)`.
- `has_async_alloc == false` → `cuMemAlloc_v2` and `cuMemFree_v2`, and **`CudaSlice::drop` calls `cuStreamSynchronize` before every free** [inspected: `core.rs:866-873`].

So a single device attribute silently selects between two different driver subsystems, one of which (stream-ordered pools) is newer and much less exercised on Pascal. What does Pascal report? **[unverified].** Nothing in the nvdriver docs read for this pass states the value of attribute 115 on GP102/GP104, and this pass did not query it. Two consequences:

- If nvdriver reports 1 but its pool implementation is incomplete, every `alloc_zeros` in the engine fails with a pool-related error, and the engine has no way to fall back to `cuMemAlloc`.
- If nvdriver reports 0 (likely on legacy pre-GSP Pascal, but not established), the engine takes the classic path *and* pays a full stream synchronize per buffer drop. That is slower but strictly more conservative.

**Test:** print attribute 115 (and 116 `MEMORY_POOL_USAGE` if present) under both drivers before running `check-cuda`. This is a five-line probe and should be part of the minimal harness in Sec.12.

Allocation sizes are tiny: the largest single buffer in the acceptance gate is the 257×257 `f32` scale/identity matrix at 264,196 bytes (`src/main.rs:37-44`), and the pipeline workspace is three 257-float buffers per workspace (`src/cuda.rs:277-295`). Total device footprint is well under 1 MB. Allocation granularity — whatever it is on Pascal — cannot cause a failure at these sizes; it can only make the driver's reported free memory differ, which this engine never reads (it never calls `cuMemGetInfo`, `cuDeviceTotalMem`, or NVML).

The practical memory consequence of nvdriver on these cards is **capacity, not correctness**: the legacy pre-GSP path reserves `min(total/8, 512 MiB)` at the top of VRAM [inspected: `docs/MEMORY_ACCOUNTING.md:86-116`]. The GP104 report measures exactly this: 8192 MiB installed, 7680 MiB usable under `nvidia_rs` vs 8107 MiB under stock [inspected: `docs/FIELD-REPORT-gtx-1080-gp104.md:45,13`]. 8192 − 512 = 7680 confirms the reserve arithmetic **[inferred]**. The same rule would put the GP102 cell at roughly 10,752 MiB usable rather than stock's ~11,150 MiB **[inferred]**. The engine does not care; a future real-model path would.

### 7.3 Streams

Exactly one stream is created per `Cuda`, non-blocking (`CU_STREAM_NON_BLOCKING`), via `new_stream()` [inspected: `core.rs:726-741`; `result.rs:678`]. Creating the *first* stream triggers `cuCtxSynchronize` because event tracking is on [inspected: `core.rs:733-736`]. There is no default-stream use, no stream priority, no cross-stream dependency, and no second stream anywhere in the engine.

Under nvdriver this is the least risky primitive after `cuDeviceGet`. The one documented nuance is wake latency: nvdriver's `ga10x_events=1` "delivers RM events … so blocking-sync waits wake right away instead of hitting libcuda's 100 ms fallback timer" and is scoped to GA10x and GV100 [inspected: `docs/MODULE_PARAMETERS.md:48`]. If Pascal pre-GSP lacks that prompt wake, each `cuStreamSynchronize` could round up to the fallback interval **[inferred]**. The engine synchronizes a lot: once after weight upload (`src/cuda.rs:248`), once per `apply_resident` (`:116-118`), once per pipeline evaluation (`:356-360`), plus once per slice free on the non-pool path. `check-cuda` performs well over a hundred synchronizations. A 100 ms floor would turn a sub-second gate into tens of seconds — still passing, visibly slower, and easy to misread as "nvdriver is slow" rather than "the wake path is different". **Measure wall time per `check-cuda` under both drivers before drawing any performance conclusion.**

### 7.4 Copies

`clone_htod` / `memcpy_htod` / `memcpy_dtoh` all compile to the *async* driver calls (`cuMemcpyHtoDAsync_v2`, `cuMemcpyDtoHAsync_v2`) on the engine's non-blocking stream [inspected: `result.rs:1010,1048`]. The host buffers are ordinary Rust `Vec`/slices — **pageable**, not pinned. libcuda handles pageable async copies by staging through an internal pinned buffer, which in practice makes small copies synchronous; that behaviour is inside libcuda and unaffected by the kernel driver, but the *pinning* ioctls and DMA mappings underneath are nvdriver's. The engine never calls `cuMemHostRegister`, `cuMemHostAlloc`, or `alloc_pinned`.

On this host the copies are 68 bytes (17 floats) to 1,028 bytes (257 floats) — far below any DMA-engine threshold, so the copy engine's behaviour at size is not a factor.

### 7.5 Launches

Three launches per pipeline evaluation at most (`matvec` per linear layer, one pointwise per ReLU/AddInput), each `cuLaunchKernel` with 10 arguments at most (`src/cuda.rs:139-147`) or 3 for pointwise (`:169-178`). Arguments are pointers to stack values (`&rows`, `&cols`, `&count`) and device pointers, exactly as the driver API expects. Launch errors are only *submission* errors; execution faults surface at the next synchronize.

Under nvdriver the launch path is the actual compute bring-up: channel, GPFIFO, GR context, SASS. It is also the step where a partial implementation can **hang rather than error**. nvdriver's own Pascal history includes GO_IDLE timeouts in the graphics path [inspected: `docs/pascal-validation-2026-12-03/README.md:78-87`] and CE allocation failures [inspected: `:53-57`]. The engine has no watchdog and no timeout: a wedged `cuStreamSynchronize` blocks the process indefinitely. Any nvdriver run must therefore be wrapped in `timeout`, and a `timeout` kill must be treated as a **stop signal**, not a test failure to retry — this is nvdriver's own guidance for its probes [inspected: `docs/cmp50hx-bar1-64m-confirm-v1-2026-12-22-1032.md:49`].

### 7.6 Synchronisation and error visibility

`evaluate` deliberately drains work before borrowed host slices go out of scope and keeps the *first* error between enqueue and sync (`src/cuda.rs:352-363`):

```rust
let enqueue = self.enqueue(input, &mut output);
let sync = self.pipeline.backend.stream.synchronize()...;
let result = enqueue.and(sync);
```

That is the right shape for a driver whose errors may arrive late. It also means a launch-submission success followed by a fault produces a sync error, and the workspace is marked failed (`:362`) so the next `evaluate` refuses rather than reusing poisoned buffers. Under nvdriver, a faulted context may make *every* subsequent call fail; the workspace poisoning prevents the engine from pretending otherwise.

---

## 8. Two-GPU handling

- **Ordinal parsing.** `device(value)` parses `usize`, rejecting negatives and junk with `Error::Request` [inspected: `src/main.rs:14-19`]. `Cuda::new` rejects ordinals above `i32::MAX` before touching the driver [inspected: `src/cuda.rs:53-56`]. There is no upper bound check against `cuDeviceGetCount`; an out-of-range ordinal surfaces as `cuDeviceGet`'s `CUDA_ERROR_INVALID_DEVICE` (101) or `CUDA_ERROR_INVALID_VALUE`.
- **Per-device state.** Each `Cuda` owns one primary context, one stream, one loaded module and three functions. Two devices in one process would mean two `Cuda` values; the CLI never does this — it runs one ordinal per invocation (`src/main.rs:201-212`, `:319-330`). There is no P2P, no peer copy, no shared allocation.
- **Enumeration order.** `cuDeviceGet(ordinal)` uses CUDA's visible-device ordering, which defaults to fastest-first and is affected by `CUDA_VISIBLE_DEVICES`. Under nvdriver, device enumeration is whatever the RM lists; the dual-GP102 report records one load in 32 where `cuDeviceGetCount` returned 1 and `cuDeviceGet(1)` returned **101** [inspected: `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:118-127`]. The engine's error would be a clean `CUDA initialization: DriverError(101, "invalid device ordinal")`, which is diagnosable — but a *renumbered* pair would be silent.
- **Mitigation already present:** the engine prints `device {n}: {name}, sm_{major}{minor}` (`src/cuda.rs:82`) and `check-cuda` echoes it first (`src/main.rs:92`). Any run intended as evidence should assert the name matches the intended card, not just the ordinal.
- **Recommended:** run both cards explicitly (`check-cuda 0`, `check-cuda 1`) under each driver, and confirm the two names cover the GP102 cell and the GP104 cell. A run that only ever exercised one card is not two-GPU evidence.

---

## 9. Error mapping and why fail-closed must survive

### What `DriverError` actually is

The task brief asks for "DriverError variants". There are none. In cudarc 0.19.10 `DriverError` is a newtype over the raw `CUresult`:

- `result()` maps `CUDA_SUCCESS → Ok`, everything else → `Err(DriverError(code))` [inspected: `driver/result.rs:25-30`].
- `Debug` and `Display` both call `cuGetErrorString(code)` **at format time**, producing e.g. `DriverError(999, "unknown error")` [inspected: `result.rs:57-79`].
- The engine formats with `{err:?}` inside `cuda_error(stage)` (`src/cuda.rs:14-16`), so every message carries the stage plus libcuda's own string.

Three properties follow. First, **the error text comes from libcuda, not nvdriver**, so a code nvdriver returns is translated by stock userspace and will read sensibly even for codes stock would rarely produce. Second, **if `cuGetErrorString` itself fails** the message degrades to `<Failure when calling cuGetErrorString()>` [inspected: `result.rs:65-69`] — a real possibility in a half-initialised driver. Third, there is **no structured variant to match on**: the engine cannot distinguish "out of memory" from "illegal address" except by string. That is a defensible choice for a fixture gate and a limitation for any future retry policy.

### Codes to expect under nvdriver, with provenance

| Code | Name | Where nvdriver's docs observed it |
| ---: | --- | --- |
| 0 | success | everywhere; proves only the call returned |
| 100 | `NO_DEVICE` | `cuInit` on P104 diagnostics [inspected: `docs/pascal-validation-2026-12-03/README.md:85`] |
| 101 | `INVALID_DEVICE` | `cuDeviceGet(1)` after a two-card reload [inspected: `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:122`] |
| 401 | `ILLEGAL_STATE` | `cuDevicePrimaryCtxRetain` on P100 [inspected: `docs/pascal-validation-2026-12-03/README.md:57`; `docs/pascal-validation-2026-12-03/pascal-d01-upstream-retest.md:21`] |
| 801 | `NOT_SUPPORTED` | context retain on P100 [inspected: `docs/pascal-validation-2026-12-03/README.md:47`; `pascal-d01-upstream-retest.md:7,45`] |
| 803 | `SYSTEM_DRIVER_MISMATCH` | `cuInit` when the version negotiated does not match [inspected: `docs/MODULE_PARAMETERS.md:45-46`; `docs/pascal-validation-2026-12-03/README.md:30`] |
| 999 | `UNKNOWN` | `cuInit` / `cuDevicePrimaryCtxRetain` on GP106 `master`, and `cuInit` when the UVM sysfs probe fails [inspected: `docs/GPU_SUPPORT_MATRIX.md:73`; `docs/INSTALL.md:397`] |

803 deserves emphasis. It is not a hardware fault; it is a version-negotiation fault. nvdriver's `driver_version=auto` with `strict_version_check=0` lets each open keep the version it negotiated, and the docs warn that a 620-series `nvidia-smi` can change the version a later 580-series CUDA process sees, causing `cuInit` to fail with 803 [inspected: `docs/MODULE_PARAMETERS.md:44-46`]. On this host the userspace is `580.196.11`; if nvdriver is loaded with `driver_version=auto` and anything else negotiates first, the engine could fail at `cuInit` for a reason that has nothing to do with Pascal. Pinning `driver_version=580.196.11` (or the exact userspace version) removes that variable.

### Why the engine must keep failing closed

`Error::Backend` is returned for every CUDA failure and there is no CPU path in `Cuda` at all — `src/cuda.rs:53-84` either produces a working `Cuda` or an error. `README.md:38` states the rule ("Explicit CUDA requests fail rather than silently switching to CPU"), and `docs/architecture.md:17` repeats it. Three reasons this must not change when adding nvdriver support:

1. **A silent CPU fallback would forge the acceptance signal.** The gate's only output is `CUDA parity PASS` plus exit 0 (`src/main.rs:176`). If a driver failure fell back to CPU, the token comparison would still pass and the operator would conclude nvdriver works.
2. **Driver failures are not transient in the way that invites retry.** Context creation 999, illegal state 401 and no-binary 209 are bring-up faults; retrying on CPU hides a broken driver rather than working around a hiccup.
3. **The project's evidence discipline depends on it.** DEV-01 is explicitly "Hardware open … real launch still unverified" [inspected: `docs/parity/strata-v0.2.38.md:20`]. A fallback would make that row impossible to close honestly.

What *should* change is diagnosability, not semantics: adding `cuDriverGetVersion` and `nvrtcVersion` to the failure message would let one line distinguish "wrong libcuda", "wrong NVRTC" and "driver cannot create a context". That is an additive change with no effect on fail-closed behaviour.

---

## 10. Detection and probe heuristics: what each proves

| Probe | Reads | Proves | Does **not** prove |
| --- | --- | --- | --- |
| `ls /sys/module/nvidia_rs` | sysfs | `nvidia_rs.ko` is loaded | that any GPU is bound, that engines armed, that CUDA works |
| `cat /sys/module/nvidia/initstate` | sysfs | a driver is presenting the stock module name and is `live` | **which** driver: nvdriver creates this as a link to `nvidia_rs` when it owns major 195 [inspected: `docs/INSTALL.md:375`] — so `live` is ambiguous by design |
| `cat /sys/module/nvidia_uvm/initstate` | sysfs | the UVM name resolves and is live | whether UVM is nvdriver's built-in or stock `nvidia-uvm.ko`; also whether a stale `/dev/nvidia-uvm` node will still break `cuInit` [inspected: `docs/INSTALL.md:397`] |
| `/proc/driver/nvidia/version` | procfs | an NVRM version string exists | provenance: nvdriver logs `already exists; skipping procfs tree` when a stale tree is present, and the GB203 report could not establish which driver created it [inspected: `docs/GB203_NVML_AND_CUDA.md:25-30`] |
| `nvidia-smi -L` | NVML ioctls | NVML path answers and enumerates | CUDA context, memory allocation, or launch — contradicted by GP106 [inspected: `docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md:4`] |
| `cuDriverGetVersion` | libcuda | the userspace library's version | the kernel module's version, under nvdriver; the mapping is **[unverified]** |
| `is_culib_present()` | `dlopen` | a file with a matching soname loads | that it is the right library (stub hazard), or that any device exists |
| `cuInit(0)` | libcuda → driver | the driver accepted initialisation; sysfs/`nvidia-modprobe` preconditions passed | enumeration, context, memory, launch |
| `cuDeviceGetCount` / `cuDeviceGet(i)` | RM | devices are listed under the expected ordinals | that ordinals map to the expected physical cards; the dual-GP102 flake returned 1 where 2 were expected [inspected: `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:118-127`] |
| `cuDevicePrimaryCtxRetain` | RM | a context can be created — the historical Pascal cliff | that SASS can load or execute |
| `cuMemAlloc_v2`/`Async` | RM/UVM | memory allocation and mapping | that the allocation is usable by a kernel |
| `cuModuleLoadData(PTX)` | libcuda JIT + RM | JIT succeeded **and** the context accepted a module | that the kernel runs |
| launch + sync + D2H compare | everything | the only end-to-end proof | performance, other shapes, other models |
| `nm -D libcuda.so.1 \| grep cuLaunchKernel` | ELF | the symbol is exported | anything about behaviour; also irrelevant to nvdriver, which does not supply this file |
| module params (`runtime_engines`, `driver_version`, `pci_target`) | sysfs | how the module was configured; `runtime_engines=1` is required for the runtime worker to start on first open [inspected: `docs/RMAPI_CLIENT_ABI.md:96-107`] | whether bring-up succeeded |

The ordering in that table is also the correct **escalation order** for a support script: each row is strictly weaker than the one below it, and no row above "launch + compare" can close a compatibility question.

---

## 11. Compatibility matrix per call

Legend: **W** = expected to work with strong evidence; **R** = at risk (works in some configurations, documented failures nearby); **U** = unknown for this board/commit; **N/A** = not nvdriver's concern.

| # | Call | Expectation | Evidence | Test |
| ---: | --- | --- | --- | --- |
| 1 | `dlopen libnvrtc.so*` | W | host has 12.9.86 **[measured]** | `compile-ptx` exits 0 |
| 2 | `nvrtcCompileProgram(compute_61)` | W | NVRTC is userspace; 12.8/12.9 support Pascal **[inferred]** | PTX contains `.target sm_61`; `ptxas -arch=sm_61` assembles |
| 3 | `dlopen libcuda.so*` | W | stock userspace by design [inspected: `README.md:9-11`] | `ldd`/`strace` |
| 4 | `cuInit(0)` | R | works on GP104 branch and dual GP102; 999 on GP106 master; 999 if UVM sysfs probe fails | `check-cuda` prints device line |
| 5 | `cuDeviceGet(0/1)` | R | 101 observed after a dual-card reload [inspected: `FIELD-REPORT-tesla-p40-dual-gp102.md:122`] | enumerate both cards |
| 6 | `cuDeviceGetName` | W | `nvidia-smi` and CUDA both report names on Pascal | name matches `lspci` |
| 7 | `cuDeviceGetAttribute(75/76)` | W | CC 6.1 reported on GP104 [inspected: `FIELD-REPORT-gtx-1080-gp104.md:13`] | prints `sm_61` |
| 8 | `cuDeviceGetAttribute(115)` | U | not documented for Pascal in any source read | probe prints 0/1 |
| 9 | `cuDevicePrimaryCtxRetain` | R | 999/401/801 on Pascal branches; works on GP104 branch and dual GP102 | first hard gate |
| 10 | `cuCtxSetCurrent` | W | implied by every working CUDA run | — |
| 11 | `cuStreamCreate` | W | streams pass in nvdriver parity suites on Turing/Ampere [inspected: `docs/v100-notes.md:34`] | stream created |
| 12 | `cuMemAlloc_v2` | W | VRAM gates allocate 7168 MiB on GP104 [inspected: `FIELD-REPORT-gtx-1080-gp104.md:40-55`] | 257^2 f32 alloc |
| 13 | `cuMemAllocAsync` | U | only relevant if #8 = 1 | same |
| 14 | `cuMemsetD8Async` | W | implied by zeroed VRAM gates | zeros read back |
| 15 | `cuMemcpyHtoDAsync_v2` | W | 12.2/12.5 GB/s pinned H2D measured on GP104 [inspected: `FIELD-REPORT-gtx-1080-gp104.md:48-49`] | 17-float upload |
| 16 | `cuMemcpyDtoHAsync_v2` | W | same | 257-float readback |
| 17 | `cuEventCreate/Wait/Record` | W | events in parity suites; event-sync within 1 us of stock on Turing [inspected: `docs/FIELD_REPORTS.md:140`] | implicit in every copy |
| 18 | `cuModuleLoadData(PTX)` | R | JIT is stock libcuda; the RM side must accept a module. No Pascal PTX-load evidence found | load `compute_61` PTX |
| 19 | `cuModuleGetFunction` ×3 | R | depends on #18 | three lookups |
| 20 | `cuLaunchKernel` | R | launches verified on GP104 branch and dual GP102; unknown on master | compare 257×17 vs CPU |
| 21 | `cuStreamSynchronize` | W | every working run synchronises; wake latency may differ | wall-clock per sync |
| 22 | `cuMemFree_v2` / `Async` | W | allocation/free cycles in parity suites | VRAM returns to baseline |
| 23 | `cuDevicePrimaryCtxRelease_v2` | W | clean unload/rollback documented [inspected: `FIELD-REPORT-gtx-1080-gp104.md:142`] | process exits cleanly |
| 24 | NVML / `nvidia-smi` | N/A | engine never calls it | — |
| 25 | unified memory, graphs, IPC, P2P | N/A | not used | — |

Read the matrix as: 17 of 22 relevant calls are W or N/A, 5 are R, and exactly 2 (`cuMemAllocAsync`, and by extension the whole pool path) are U-but-conditional. The risk is concentrated in the context/module/launch trio, i.e. nvdriver's compute bring-up, not in the engine's use of CUDA.

---

## 12. What would falsify compatibility, and the smallest probe

### Falsifiers, in order of decisiveness

1. `cuDevicePrimaryCtxRetain` returns non-zero on either card at `1980a84` → the engine cannot run at all; compatibility is false for this host/commit.
2. Context succeeds but `cuModuleLoadData` on `compute_61` PTX fails with 200/209/218 → PTX path broken; the engine has no cubin fallback, so compatibility is false without an engine change.
3. Module loads but a launch produces wrong results outside 1e-5 → compute is not correct; compatibility is false regardless of exit status.
4. Launch hangs and `timeout` kills the process → compatibility is unproven and the machine should be treated as at risk (nvdriver's own warning: a failed bring-up can hang the machine [inspected: `README.md:59-61`]).
5. Everything passes on card 0 but `cuDeviceGet(1)` returns 101 → single-GPU compatibility only; the engine's two-GPU story is false.
6. `check-cuda` passes but a second invocation immediately after fails → state/teardown bug; not acceptable for repeated QA runs.
7. `check-cuda` passes on proprietary and fails on nvdriver **for the same binary and same userspace** → clean attribution to the kernel module; this is the experiment's whole point.

### The smallest cudarc probe

`check-cuda` is already close to minimal but does more than needed (four fixtures, two workspaces, three dispatch rounds). For a first contact with a new driver, use a probe that fails as early and as legibly as possible. The sequence, using only APIs the engine already depends on:

1. `unsafe { cudarc::driver::sys::is_culib_present() }` — expect `true`; print result.
2. `CudaContext::new(0)` — expect `Ok`; print `ctx.name()`, `compute_capability()`, and `ctx.attribute(MEMORY_POOLS_SUPPORTED)`.
3. `cudarc::nvrtc::compile_ptx_with_opts(SRC, opts with --gpu-architecture=compute_61, fmad=false)` — expect `Ok`; print `ptx.to_src().lines().take(3)` (shows `.version` and `.target`).
4. `ctx.load_module(ptx)` — expect `Ok`; this is the JIT + RM gate.
5. `module.load_function("matvec_f32")` — expect `Ok`.
6. `stream.alloc_zeros::<f32>(257)` and `stream.clone_htod(&weights_257x17)` — expect `Ok`.
7. `launch_builder(...).arg(out).arg(w).arg(x).arg(&257u32).arg(&17u32).launch(cfg)` — expect `Ok`.
8. `stream.memcpy_dtoh(&out, &mut host)` then `stream.synchronize()` — expect `Ok`.
9. Compare against the CPU loop with `|gpu-cpu| <= 1e-5 + 1e-5*|cpu|`; print max delta.
10. Drop everything; process exits 0.

Pass criterion: steps 1–9 all succeed, max delta within tolerance, exit 0, and the process terminates without a hang. Anything less is a fail, and the failing step number is the finding.

### Run order (this matters more than the probe)

1. **Proprietary baseline first.** Capture `check-cuda 0` and `check-cuda 1` on `580.196.11`, recording wall time, the printed device lines, and the exact max-delta values. This is the first-ever compute_61 execution and it must not be confounded with a driver swap.
2. Same binary, same userspace libraries, nvdriver loaded with a pinned `driver_version=580.196.11`, `runtime_engines=1`, and the correct `pci_target`.
3. Run the probe above before `check-cuda` on the nvdriver side; if the probe fails, do not run the full gate (it only produces a less legible version of the same failure).
4. Repeat step 1 after rollback to confirm the binary and userspace were unchanged.
5. If the no-major-195 configuration is used, invoke through `tools/rmapi_namespace_launcher.py` or set the major-195 ownership mode; otherwise `cuInit` fails for reasons unrelated to compute.

Negative controls worth running once: (a) `LD_LIBRARY_PATH` pointing at `/opt/cuda/lib64/stubs` to confirm the stub-library failure is reported clearly; (b) `check-cuda 9` to confirm the out-of-range ordinal path; (c) unset NVRTC visibility to confirm the pre-device error text.

---

## 13. Risk register

| ID | Risk | Likelihood | Impact | Evidence | Mitigation |
| --- | --- | --- | --- | --- | --- |
| R1 | `cuDevicePrimaryCtxRetain` fails on GP102/GP104 at `1980a84` | Medium | Blocks everything | GP106 master 999; P100 401/801; branch-only success on GP104/GP102 | Probe first; test both cards; record exact code |
| R2 | `master` lacks the Pascal fixes present on the field-report branches | Medium-high | R1 realised | GP104 report at `aaeb3499`, 634 commits behind master [inspected: `FIELD-REPORT-gtx-1080-gp104.md:4`] | Test at `1980a84`, not at a branch; if it fails, retest the named PR heads |
| R3 | compute_61 PTX/JIT path never exercised, on any driver | Certain (until run) | Unknown | All evidence is compute_89 [inspected: `README.md:44`] | Proprietary baseline first |
| R4 | Attribute 115 selects `cuMemAllocAsync` on a driver with incomplete pools | Low-medium | Allocation failures | Not documented either way | Probe prints 115; if 1 and allocation fails, that is the finding |
| R5 | Context sync wake adds ~100 ms per synchronize on Pascal | Medium | Slow gate, misread as "slow driver" | Prompt-wake parameter scoped to GA10x/GV100 [inspected: `MODULE_PARAMETERS.md:48`] | Time both drivers; report wall time, not just pass/fail |
| R6 | Launch or sync hangs; process unkillable in D state | Low | Machine-level | nvdriver warns bring-up can hang the box [inspected: `README.md:59-61`]; timeouts are stop signals [inspected: `docs/cmp50hx-bar1-64m-confirm-v1-2026-12-22-1032.md:49`] | `timeout -k`, disposable host or VFIO, never retry a timeout |
| R7 | `cuInit` 803 from version negotiation with mixed userspace | Low | Startup failure, looks like hardware | Documented [#1581] via [inspected: `MODULE_PARAMETERS.md:44-46`] | Pin `driver_version=580.196.11` |
| R8 | `cuInit` 999 because UVM sysfs/node shim is missing | Medium | Startup failure | [inspected: `docs/INSTALL.md:397`] | Confirm both `initstate` links and `/dev/nvidia-uvm` binding |
| R9 | Stub `libcuda.so` shadows the driver | Low | Confusing failure | Candidate order puts `libcuda.so` first [inspected: cudarc `lib.rs:218-241`] | Sanitise `LD_LIBRARY_PATH`; assert `libcuda.so` target |
| R10 | NVRTC 12.9 vs documented 12.8 changes ISA/behaviour | Low | Evidence staleness | Host 12.9.86 **[measured]** | Record `nvrtcVersion` in evidence; update README |
| R11 | Silent CPU fallback introduced later to "make nvdriver pass" | Low | Forges acceptance | — | Keep fail-closed; review any change to `Cuda::new` |
| R12 | Two-GPU enumeration flake (count=1) makes card-1 runs intermittent | Low | Retest noise | 1 in 32 loads [inspected: `FIELD-REPORT-tesla-p40-dual-gp102.md:132-137`] | Assert device name; rerun rather than reinterpret |
| R13 | Reduced VRAM (512 MiB reserve) breaks a future real-model path | Not now | Future | [inspected: `MEMORY_ACCOUNTING.md:86-116`; `FIELD-REPORT-gtx-1080-gp104.md:45`] | Track as a capacity item, not a fixture blocker |
| R14 | Drop-time errors misattributed by cudarc's sticky error slot | Medium (when errors occur) | Misleading diagnosis | [inspected: `core.rs:502-529`, `855-874`] | Read the whole message chain; prefer the probe over the full gate |

---

## 14. Owner decisions

**D1 — Do not claim nvdriver CUDA support from branch evidence.** The compatibility statement must be scoped to "nvdriver `1980a84`, GP102/GP104, `check-cuda` passes", or it must not be made. Owner: research lead. Trigger: first nvdriver run.

**D2 — Run the proprietary compute_61 baseline before touching nvdriver.** This is a change to the test sequence, not the code. Without it, a failure cannot be attributed. Owner: engine maintainer. Cost: one command.

**D3 — Keep the fail-closed contract, and improve the message instead.** Add `cuDriverGetVersion` and `nvrtcVersion` to the failure text (and ideally to the success line) so one line identifies the three likely culprits. Do **not** add a CPU fallback, a retry, or an automatic alternate driver. Owner: engine maintainer. This is the only code change this research recommends.

**D4 — Decide whether the engine must run under the namespace launcher or major-195 ownership.** If nvdriver is to be a supported path, the documented invocation must include one of them; otherwise every user hits a `cuInit` failure unrelated to compute. Owner: platform. Options: document `compat_chardev_major=1`/`AUTOLOAD=1` as required, or document the launcher wrapper. Either is acceptable; silence is not.

**D5 — Record toolchain versions in CUDA evidence.** Every future evidence line should carry NVRTC version, PTX ISA, driver version, kernel module identity, and board name. The current "PTX 8.7 / CUDA 12.8" line is already drifting from the host (12.9.86). Owner: QA.

**D6 — Pin `driver_version` in any nvdriver test recipe.** `auto` plus mixed userspace is a documented 803 source. Owner: platform.

**D7 — Do not pursue attribute-115 workarounds pre-emptively.** If Pascal reports pools as supported and allocation fails, the correct response is a bug report with the exact code, not an engine-side switch to `cuMemAlloc` (cudarc exposes no such switch without patching). Owner: research lead.

---

## 15. References

Engine (all at `7e0de4e`):

- `src/cuda.rs` — entire CUDA backend; lines cited inline.
- `cuda/matvec.cu` — kernels.
- `src/main.rs:36-178` — `check-cuda` gate; `:319-341` — CLI wiring.
- `src/lib.rs:42-61` — `Error`; `:101-130` — backend contracts; `:378-401` — `check_parity`.
- `src/pipeline.rs:56-76` — pipeline contracts and width check.
- `Cargo.toml:21`, `Cargo.lock:268-271` — cudarc pin and features.
- `README.md:29-52` — acceptance statement and offline Ada evidence.
- `docs/architecture.md:17` — backend behaviour and no-fallback rule.
- `docs/parity/strata-v0.2.38.md:20` — DEV-01 status.
- `docs/qa/2026-12-22-resident-activations.md:10-11`, `docs/qa/2026-12-22-smollm2-cpu.md:7` — NVRTC 12.8/PTX 8.7 evidence and the missing-driver run.

cudarc 0.19.10 (`~/.cargo/registry/src/index.crates.io-*/cudarc-0.19.10`):

- `src/lib.rs:199-242` — candidate names and panic behaviour.
- `src/driver/safe/core.rs:48-96` (context), `:290-370` (name/CC/bind), `:664-741` (stream drop/create), `:855-874` (slice drop), `:1180-1290` (event sync), `:1600-1760` (alloc/copy), `:2253-2279` (module drop/load).
- `src/driver/safe/launch.rs:208-236` — launch.
- `src/driver/result.rs:25-79` (error type), `:88-161` (init/device), `:459-471` (primary ctx), `:678-730` (stream), `:831-1048` (memory/copies), `:1167-1183` (module), `:1333` (launch).
- `src/driver/sys/mod.rs:1199-1239` (attributes), `:16868-16911` (dynamic loading).
- `src/nvrtc/safe.rs:16-90` (Ptx), `:100-190` (compile), `:244-286` (options); `src/nvrtc/sys/mod.rs:529-552`.
- `build.rs:70-140` — version feature precedence.

nvdriver (`1980a84`):

- `README.md:9-27, 35-58` — scope, unmodified userspace, families, bring-up warning.
- `docs/GPU_SUPPORT_MATRIX.md:41-44, 67-73` — Pascal rows, GP106 master 999, P4/TU117 reports.
- `docs/INSTALL.md:370-410` — `initstate` shims, `cuInit` 999, launcher.
- `docs/MODULE_PARAMETERS.md:18-51` — parameters, `driver_version`/803, `ga10x_events`.
- `docs/RMAPI_CLIENT_ABI.md:6-121` — nodes, escapes, first-open semantics.
- `docs/MEMORY_ACCOUNTING.md:22-116` — GSP vs legacy reserves.
- `docs/PERFORMANCE.md:5-60` — V100 and AD107 head-to-head, cold init.
- `docs/INFERENCE_MEMORY.md:28-32` — inference `NOT_RUN`.
- `docs/GPU_BRINGUP_GUIDE.md:245-345` — session node, "do not verify with nvidia-smi/cuInit".
- `docs/GB203_NVML_AND_CUDA.md:9-33` — clean-state NVML/CUDA client path and its caveats.
- `docs/FIELD-REPORT-gtx-1080-gp104.md:3-4, 13-17, 36-76, 128-143` — GP104 CUDA, memory, replay, rollback.
- `docs/FIELD-REPORT-tesla-p40-dual-gp102.md:3-5, 71-141` — dual GP102 CUDA, enumeration flake.
- `docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md:4, 63` — master 999 at primary ctx.
- `docs/pascal-validation-2026-12-03/README.md:6-137` — historical Pascal context failures (100/401/801/803).
- `docs/FIELD_REPORTS.md:140, 148-190` — Turing/Ada paired results and event-sync deltas.
- `docs/v100-notes.md:34` — 77/77 parity incl. NVRTC, streams, events.
- `docs/KERNEL_COMPAT.md:1-3` — kernel range.

---

## Appendix A — ordered call trace of `check-cuda 0` (as written, before any nvdriver change)

1. `is_culib_present()` (nvrtc) — `src/cuda.rs:20`.
2. `is_culib_present()` (driver) — `:58`.
3. `cuInit(0)`, `cuDeviceGet(0)`, `cuDevicePrimaryCtxRetain`, `cuDeviceGetAttribute(115)`, `cuCtxSetCurrent` — `:61`.
4. `cuDeviceGetName` — `:62`.
5. `cuDeviceGetAttribute(75)`, `(76)` — `:63-65`.
6. NVRTC: create/compile/get-log/get-PTX/destroy for `compute_61` — `:66`, `:23-31`.
7. `cuModuleLoadData` — `:67`.
8. `cuModuleGetFunction` ×3 — `:73-75`.
9. `cuStreamCreate` + first-stream `cuCtxSynchronize` — `:76`.
10. Per workspace: `cuMemAlloc`/`Async` + `cuMemsetD8Async` + 2× `cuEventCreate`, three buffers — `:280-289`, `:102-105`.
11. Per evaluation: `cuMemcpyHtoDAsync_v2`, then per layer `cuLaunchKernel` (with event waits/records), then `cuMemcpyDtoHAsync_v2`, then `cuStreamSynchronize` — `:307-340`, `:344-364`.
12. Weight upload per linear layer: `cuMemAlloc` + `cuMemcpyHtoDAsync_v2` + `cuStreamSynchronize` — `:243-257`.
13. Buffers dropped: `cuMemFree_v2` (preceded by `cuStreamSynchronize` when attribute 115 = 0) or `cuMemFreeAsync` — cudarc `core.rs:855-874`.
14. Context dropped: `cuDevicePrimaryCtxRelease_v2`.

Counts for one successful run: 2 library probes, 5 device/context calls, 1 NVRTC compile, 1 module load, 3 function lookups, 1 stream, roughly 10–20 allocations, 4+ launches per fixture evaluation, and one synchronize per evaluation plus one per free on the classic path. The gate is small; the call *variety* is what an alternate driver has to satisfy.

## Appendix B — host inspection log (read-only, this pass)

| Command | Result |
| --- | --- |
| `cat /proc/driver/nvidia/version` | `NVRM version: NVIDIA UNIX x86_64 Kernel Module 580.196.11` |
| `ls -d /sys/module/nvidia*` | `nvidia`, `nvidia_uvm` present; no `nvidia_rs` |
| `cat /sys/module/nvidia/initstate`, `…/nvidia_uvm/initstate` | `live`, `live` |
| `ls -l /dev/nvidia*` | `nvidia0`, `nvidia1`, `nvidiactl`, `nvidia-modeset`, `nvidia-uvm`, `nvidia-uvm-tools`, `nvidia-caps/nvidia-cap1` |
| `ldconfig -p \| grep libcuda` | `/usr/lib/libcuda.so`, `/usr/lib/libcuda.so.1`, plus 32-bit |
| `readlink -f /usr/lib/libcuda.so` | `/usr/lib/libcuda.so.580.196.11` |
| `ldconfig -p \| grep nvrtc` | `/opt/cuda/lib64/libnvrtc.so`, `.so.12`, builtins 12.9 |
| `readlink -f /opt/cuda/lib64/libnvrtc.so.12` | `/opt/cuda/targets/x86_64-linux/lib/libnvrtc.so.12.9.86` |
| `ls /opt/cuda/lib64/stubs` | includes `libcuda.so` (stub), not on the loader path |
| `ls -d /usr/local/cuda*` | no match (Arch layout uses `/opt/cuda`) |
| `env \| grep -i cuda` | `CUDA_PATH=/opt/cuda`; no `LD_LIBRARY_PATH`, no `NVIDIA_DRIVER_CAPABILITIES` |

No GPU query, no device open, no module operation was performed.
