# Ada and GB20x CUDA path coverage in the pinned nvdriver source

**Date:** 2026-12-24
**Item:** queue 27 — "Audit pinned nvdriver source for Ada/GB20x CUDA path coverage".
**Scope:** read-only source audit. No kernel module was built, installed or loaded,
no device was opened, no driver or service was touched, no GPU work ran.
**Reference checkout:** `/tmp/nvdriver-src`, `nvdriver/nvdriver`, HEAD
`1980a8461009e68ff6e8e3c843c07d84080b7af6` (`1980a84`, 2026-12-24 04:45:11 +0100,
"gpu, rmapi: Turing TLB invalidates with SYS_MEMBAR; evict L2 before GPU-cacheable
sysmem free (#1941)"). The clone is shallow: `git rev-list --count HEAD` is 1 and
`.git/shallow` contains exactly `1980a84`; no tags, no other branches, so nothing
outside that one tree is cited below. **[I]**
**Engine line under consideration:** `rustilio-engine` at `work/queue-wave2`
(`src/cuda.rs:54-91`), i.e. the CUDA surface this repository actually calls.

Evidence labels: **[I]** inspected in the pinned tree at the cited file and line;
**[U]** unverified — the text says what would settle it. No **[M]** rows: this run
measured nothing on hardware and executed nothing from the nvdriver tree.

This document answers one question only: **if the engine ran on an Ada (AD10x,
`sm_89`) or GB20x (Blackwell 2, `sm_120`) card, which parts of the CUDA path it
needs are implemented in the pinned source, and which are only claimed by reports
that cannot be re-checked from this checkout?**

---

## 1. Bottom line

1. **Ada is the better-covered family at this pin, in code and on silicon.** Every
   engine-relevant layer has a named implementation in `1980a84` (family decode,
   MMU V2, class IDs, GSP firmware signature, GSP allocation parameters, UVM class
   tuple, GSP-only RM class list), and the maintainer-verified RTX 4060 (AD107) run
   records `77/77` CUDA parity plus UVM, NVENC/NVDEC and clean unload
   (`docs/PARITY_AND_UNLOCKS.md:23`, `docs/40-series-notes.md:92-99`). The engine's
   whole call set is a subset of that suite.
2. **GB20x is wired end-to-end in source, but its silicon evidence is thinner and
   does not cover the engine's two riskiest calls.** GB20x has Blackwell-2-specific
   code (MMU V3, 57-bit VA, `0xcec0`/`0xca6f`/`0xcab5` classes, `gb20x`/`gb20y`
   firmware signatures, runlist doorbells, generic-only memory kinds, dedicated WPR2
   parameters), and there are real CUDA results on GB203/GB205/GB206. But in this
   checkout the GB203 transcript proves `cuCtxCreate_v2`, not
   `cuDevicePrimaryCtxRetain` — and the engine uses only the primary context
   (`docs/GB203_NVML_AND_CUDA.md:15`).
3. **Both families are GSP-RM only.** There is no pre-GSP path for either; the Rust
   side implements the transport, the RPC and the object model, and NVIDIA's signed
   firmware must be present and booted. Pascal's native-Rust path (§3 of
   `01-nvdriver-platform.md`) does not apply.
4. **No architecture-level refusal of Ada or GB20x exists in the CUDA path.** The
   only hard refusals found in the inspected path are Kepler pre-GSP
   (`src/nvidia/kernel/adapter_start.rs:2701`), a non-GSP family handed to the GSP
   loader (`src/nvidia/kernel/gsp_bringup.rs:4679`) and `bringup=0` level-0 opens
   (`src/nvidia/kernel/gsp_bringup.rs:4692`). Neither Ada nor GB20x hits any of them.
5. **GMCAPI driver profiles are AD10x-only**, so on GB20x the module stays on the
   580.178.04 GSP-RM path by default (`docs/DRIVER_PROFILES.md:14,56`;
   `docs/MODULE_PARAMETERS.md:47`). 620.70.06 on GB20x is a firmware/ABI matter for
   the `gsp_bringup` path, not a driver profile.
6. **Two engine-specific unknowns remain, and both are testable without new code:**
   the value of `CU_DEVICE_ATTRIBUTE_MEMORY_POOLS_SUPPORTED` (115) is not pinned
   anywhere in the tree, and no GB20x transcript in the tree exercises
   `cuDevicePrimaryCtxRetain`. The engine hard-branches on 115 and uses the primary
   context exclusively.
7. **Engine-side prerequisite, independent of the driver:** on `sm_120` the engine
   asks NVRTC for `compute_120` (`src/cuda.rs:59`), which needs a toolkit that knows
   Blackwell. `compile_ada_ptx()` separately pins `compute_89` (`src/cuda.rs:22`).
   Nothing in the engine records or asserts the toolkit generation at runtime.

---

## 2. Method

Read in the pinned tree: `src/nvidia/src/gpu/chip_arch.rs` (family decode, class
tables, MMU format, chip profile), `gpu/gsp_boot.rs` (per-family WPR2 parameters
and GSP class set), `gpu/gsp_image.rs` (per-family firmware signature section),
`gpu/gsp_resource_profile.rs` and `gpu/gsp_engine_topology.rs` (Blackwell-2-specific
resource providers), `gpu/ada_tensor_unlock.rs`, `hardware.rs` and
`hardware/generated.rs` (device→route table), `rmapi/providers/class_db.rs`
(class translation and per-chip CPU-RM class list), `rmapi/gpu.rs` (GSP-only class
routing), `uvm/interface_abi.rs`, `uvm/va_space.rs`, `uvm/mmu_v2.rs`, `uvm/mmu_v3.rs`
(UVM class tuples, VA width, PTE encodings), `kernel/gsp_bringup.rs`,
`kernel/ga10x.rs`, `kernel/adapter_start.rs` (admission and boot dispatch), the docs
named at each row, and `tools/cuda_parity_suite.c`.

Read in this repository: `src/cuda.rs`, `src/nvrtc_compat.rs`, and the earlier
driver research at `docs/research/alternate-driver-support/01-nvdriver-platform.md`
and `02-cuda-path-compatibility.md` (kept as prior work; this note does not restate
them).

Nothing was run from the nvdriver tree: no `make`, no `tools/validate_all.sh`, no
VM runner, no module load. The engine was not run either. The gate for this item is
therefore exactly what is printed in every row below: a file and line in the pinned
checkout.

---

## 3. How the pinned source identifies and admits each family

| Layer | Ada (`PMC_BOOT_42` arch `0x19`) | GB20x / Blackwell 2 (arch `0x1b`) | Source |
| --- | --- | --- | --- |
| Family decode | `0x19 → ArchFamily::Ada` | `0x1b → ArchFamily::Blackwell2` | `src/nvidia/src/gpu/chip_arch.rs:169-171` |
| Legacy `PMC_BOOT_0` decode | `0x190..=0x19f` | `0x1b0..=0x1bf` | `src/nvidia/src/gpu/chip_arch.rs:193-195` |
| MMU page-table format | Ver2 (5-level, 49-bit VA) | Ver3 (5-level, 57-bit VA) | `src/nvidia/src/gpu/chip_arch.rs:205-206` |
| Compute class | `0xc9c0` | `0xcec0` | `src/nvidia/src/gpu/chip_arch.rs:829,832` |
| 3D class | `0xc997` | `0xce97` | same lines |
| GPFIFO channel class | `0xc56f` | `0xca6f` | same lines |
| Copy-engine class | `0xc7b5` (Ampere's `AMPERE_DMA_COPY_B`) | `0xcab5` (`BLACKWELL_DMA_COPY_B`) | same lines; `src/nvidia/src/uvm/interface_abi.rs:336-338` |
| Usermode doorbell class | `0xc461` | `0xc761` | `src/nvidia/src/gpu/chip_arch.rs:858,861` |
| GSP firmware file | `gsp_ga10x.bin` | `gsp_ga10x.bin` | `src/nvidia/src/gpu/chip_arch.rs:869` |
| GSP firmware signature section | `.fwsignature_ad10x` | `.fwsignature_gb20x` / `.fwsignature_gb20y` (`0xb`/`0xc`), `_cc_gb20x` for confidential compute | `src/nvidia/src/gpu/gsp_image.rs:580,586-587` |
| GSP-RM supported / default-on | supported, default-on | supported, default-on except GB20B (`impl 0xb`) | `src/nvidia/src/hardware.rs:609-615` |
| Device→driver route | `Route::BothGsp` (e.g. RTX 4060 `0x2882`) | `Route::OpenOnly` (GB20x product IDs) | `src/nvidia/src/hardware/generated.rs:1035,1085-1087` |
| GSP-only RM class routing (the CPU-RM side that forwards to GSP-RM) | `0xc9c0`, `0xc997`, `0xc9b5` listed | `0xcec0`, `0xce97`, `0xca6f`, `0xcab5` listed | `src/nvidia/src/rmapi/gpu.rs:11939-11986` |
| Class translation to the running chip | AD102 case `([0x190, 2, 0xa1] → 0xc9c0)` | GB202 case `([0x1b0, 2, 0] → 0xcec0)` | `src/nvidia/src/rmapi/providers/class_db.rs:316,387` |

Two consequences follow directly.

- **Ada is a substitution, not a new path.** `map_class_for_arch` maps NVIDIA's
  architecture-neutral `0xc3c0`/`0xc36f`/`0xc3b5`/`0xc397` onto Ada's class IDs
  using the same table the other GSP-RM families use
  (`src/nvidia/src/rmapi/providers/class_db.rs:108-125`). The parity suite's
  checks are class-agnostic.
- **GB20x carries additional structure that Ada does not.** Beyond the class IDs,
  Blackwell 2 changes the VA width to 57 bits
  (`src/nvidia/src/uvm/va_space.rs:252-262`), switches the doorbell encoding to
  runlist (`src/nvidia/src/gpu/gsp_engine_topology.rs:121-131`), restricts the
  memory kinds to generic-only
  (`src/nvidia/src/gpu/gsp_resource_profile.rs:13-20`) and needs its own WPR2
  carveout arithmetic (`src/nvidia/src/gpu/gsp_boot.rs:498-508`). All of that is
  present at `1980a84`, i.e. GB20x is not a name-only entry.

---

## 4. GSP-RM boot prerequisites the audit can name

| Prerequisite | Ada | GB20x | Source |
| --- | --- | --- | --- |
| Signed GSP-RM image | `gsp_ga10x.bin` (+ matching `ucodes_ga10x.bin` for the 620 ABI path) | `gsp_ga10x.bin` | `src/nvidia/src/gpu/chip_arch.rs:869`; `docs/GSP_FIRMWARE.md:9-30` |
| Firmware release on the default path | 580.178.04 (or 580.196.07 when selected) | 580.178.04 | `docs/MODULE_PARAMETERS.md:47`; `docs/DRIVER_PROFILES.md:12-15` |
| Extra boot images | Ada boot ucode from the 580.x open kernel object (field note) | `nvidia/gb202/gsp/bootloader-580.bin`, plus `fmc-580.bin` on the `ga10x_gsp=1` FSP step | `docs/PARITY_AND_UNLOCKS.md:23`; `docs/50-series-notes.md:22-24` |
| WPR2 / heap parameters | Ada profile with `needs_ad102_scrubber: true` | discrete Blackwell-2 profile with `GB20X_PMU_RESERVED` and the 22 MiB + 14 MiB heap split | `src/nvidia/src/gpu/gsp_boot.rs:470-480,498-508` |
| GMCAPI driver profile | allowed (profile boots AD10x) | **not** allowed — GMCAPI path is AD10x-only | `docs/DRIVER_PROFILES.md:14,56` |
| GSP class set used by the boot handshake | GPFIFO `0xc56f`, compute `0xc9c0`, CE `0xc7b5` | GPFIFO `0xca6f`, compute `0xcec0`, CE `0xcab5` | `src/nvidia/src/gpu/gsp_boot.rs:570-595` |
| Golden-context buffer default | `0x19_6000`, `0x1_1b00`, `0x5000` | `0x28_0000`, `0x2_0000`, `0x8000` | `src/nvidia/src/gpu/gsp_resource_profile.rs:36-44` |

Both families therefore require **firmware files to be installed before the first
open**. That is an owner/pre-provisioning action, not something this audit or an
automated run may do: fetching or extracting `gsp_ga10x.bin` is a weight-class
external artifact, and loading the module is on the hard-stop list.

---

## 5. The engine's CUDA surface, call by call

The engine's surface is fixed by `src/cuda.rs:54-91`: `CudaContext::new`
(`cuInit`, `cuDeviceGet`, `cuDevicePrimaryCtxRetain`, attribute 115), name,
compute capability, one `cuModuleLoadData` with NVRTC PTX, three
`cuModuleGetFunction`, one `cuStreamCreate`, then `alloc_zeros`, H2D/D2H copies,
launches and `cuStreamSynchronize`. It never calls NVML, UVM managed memory, CUDA
Graphs, P2P or cuBLAS.

Legend: **W** = implemented and exercised by evidence in this tree for that family;
**P** = implemented, evidence is partial or off-master; **U** = not established by
anything in this checkout.

| # | Engine call | Ada | GB20x | Basis |
| ---: | --- | :---: | :---: | --- |
| 1 | `cuInit`, `cuDeviceGet`, `cuDeviceGetName` | W | P | Ada: `77/77` parity on AD107 (`docs/PARITY_AND_UNLOCKS.md:23`). GB20x: `cuInit`/`cuDeviceGet` and `nvidia-smi -L` on GB203 (`docs/GB203_NVML_AND_CUDA.md:14-17`), CUDA smoke on GB206 (`docs/50-series-notes.md:14`) |
| 2 | `cuDeviceGetAttribute(75/76)` (compute capability) | W | P | Same evidence; on GB206 a PTX kernel was launched, which requires a correct CC reading (`docs/50-series-notes.md:14`) |
| 3 | `cuDeviceGetAttribute(115)` (memory pools) | U | U | The parity suite reads and prints it (`tools/cuda_parity_suite.c:705`), but no source file pins the value per family and no transcript in the tree records the number |
| 4 | `cuDevicePrimaryCtxRetain` | W | U | Suite check exists (`tools/cuda_parity_suite.c:2116-2130`) and AD107 passed all checks. The only GB20x context transcript uses `cuCtxCreate_v2`, not the primary context (`docs/GB203_NVML_AND_CUDA.md:15`) |
| 5 | `cuStreamCreate` | W | P | Ada parity; GB20x smoke reports streams/async alloc in `ga10x_cuda_smoke` (`docs/50-series-notes.md:15`) |
| 6 | `cuMemAlloc_v2` / `cuMemFree_v2` | W | P | Ada parity; GB203 `cuMemAlloc_v2` 1 MiB + `cuMemFree_v2` (`docs/GB203_NVML_AND_CUDA.md:15-16`) |
| 7 | `cuMemAllocAsync` / `cuMemFreeAsync` (only if #3 = 1) | U | U | Suite exercises the stream-ordered allocator (`tools/cuda_parity_suite.c:1098-1102`); whether the engine's branch is taken on either family is exactly question #3 |
| 8 | `cuMemcpyHtoDAsync_v2` / `cuMemcpyDtoHAsync_v2` | W | W | Ada parity digests; GB206 `cuda_mini_parity` H2D/D2D/D2H bit-exact (`docs/50-series-notes.md:14`) |
| 9 | `cuModuleLoadData(PTX)` + `cuModuleGetFunction` | W | P | Ada parity (`77/77`); GB206 PTX kernel bit-exact (`:14`); GB203 explicitly claims no CUDA kernel result (`docs/FIELD-REPORT-gb203-5070ti.md:168`) |
| 10 | `cuLaunchKernel` | W | P | As #9. GB203's own report says nothing here supports a compute claim (`:168`) |
| 11 | `cuStreamSynchronize`, events, `cuDevicePrimaryCtxRelease_v2` | W | P | Ada clean unload and repeated runs; GB203/GB206 clean unload (`docs/50-series-notes.md:12-15`) |

Read the table as: **Ada has an end-to-end, maintainer-verified result for this
engine's exact call pattern except the allocator branch, which no source settles
for either family.** GB20x has CUDA compute results, but the tree's own GB20x
documents are careful to call themselves smoke/observed results, and the one
primary-context question is open.

### What is *not* covered, and does not matter to this engine

- MPS client support fails on Ada (`docs/PARITY_AND_UNLOCKS.md:24`, #1625). The
  engine is single-process; it never uses MPS.
- P2P, NVENC, display, Vulkan, OpenGL, PyTorch/NCCL: all outside `src/cuda.rs`.
- `cuDeviceTotalMem` is reported lower than stock on GB20x (373.75 MiB on GB206,
  `docs/50-series-notes.md:14`) and on Ada (`docs/PARITY_AND_UNLOCKS.md:23` notes
  the 4090 manual prerequisite). The engine never calls it.

---

## 6. What the silicon evidence in this checkout actually covers

| Die | Report | What it proves | What it does not |
| --- | --- | --- | --- |
| AD107 RTX 4060 | `docs/PARITY_AND_UNLOCKS.md:23`, `docs/40-series-notes.md` | GSP-RM 580.196.07 boot, NVML, hwmon, `77/77` CUDA parity, UVM, NVENC/NVDEC, display, clean unload | other Ada dies |
| AD102 RTX 4090 | `docs/PARITY_AND_UNLOCKS.md:23` (#236) | `nvidia-smi` + `37/37` CUDA parity checks, 25/25 digests vs stock | maintainer verification; needs BAR1 ≥ 512 MiB set by hand |
| AD107 / AD107GLM / AD106 / AD102 | `FIELD-REPORT-ad107-multi-distro.md`, `FIELD-REPORT-rtx-4050-laptop-ad107-615.md`, `FIELD-REPORT-rtx-4070-mobile-ad106.md`, `FIELD-REPORT-rtx-4090-ad102-615.md`, `FIELD-REPORT-rtx-4090-ad102-620-parity.md`, `FIELD-REPORT-rtx-4090-ad102-620-r13-2.md` | per-board 580 and 615/620 GSP-RM runs, CUDA round trips, parity digests | dies not named above |
| GB203 RTX 5070 Ti | `docs/GB203_NVML_AND_CUDA.md`, `FIELD-REPORT-gb203-5070ti.md` | GSP-RM 580 boot, `nvidia-smi`, client path `cuInit`/`cuCtxCreate`/1 MiB alloc/free on `f2ccce07`, clean unload (#1242) | CUDA kernel, parity, primary context; report is explicit that it is "not parity" |
| GB206 RTX 5060 Ti | `docs/50-series-notes.md:14` (#548, #776) | GSP-RM 580 boot on master, `ga10x_cuda_smoke` 7/7, `cuda_mini_parity` bit-exact PTX kernel, PyTorch/llama.cpp parity | full 77-check parity suite; P2P/NCCL on master |
| GB206 RTX 5060 | `docs/50-series-notes.md:15` (#1540) | U-only card with display, CUDA smoke (vector add, atomics, pinned async, UVM, graphs, VMM, two processes), clean unload | Vulkan, PyTorch/NCCL |
| GB205 RTX 5070 | `docs/50-series-notes.md:13` (#991) | Vulkan smoke + CUDA smoke/matmul in a VFIO guest | drawing, parity |
| GB207 RTX 5050 | `docs/50-series-notes.md:16` (#379) | level-0 first open only | anything CUDA |
| GB202 RTX PRO 6000 / server, GB202 `#1104` | `docs/GPU_SUPPORT_MATRIX.md:19` | CUDA parity, PyTorch digests, 2-GPU P2P in a VFIO guest | GeForce GB202; consumer 5090 row is "everything" unobserved (`docs/50-series-notes.md:10`) |
| GB20B (GB10 / DGX Spark), GB20x mobile | `docs/50-series-notes.md:17-18` | offline wiring only | any silicon result |

Two things this table makes plain.

1. **The GB20x coverage is real but distributed across PRs and forks.** The
   consumer-CUDA results are attached to #548, #776, #1540, #991, #1104 and a
   contributor fork at `a7d6b73`, not to a single merged master run
   (`docs/GPU_SUPPORT_MATRIX.md:21`, `docs/50-series-notes.md:11-15`). At this pin
   the code is merged; the evidence is assembled from those threads.
2. **No GB20x document in the tree reports the engine's primary-context path.**
   The cleanest GB20x transcript (`docs/GB203_NVML_AND_CUDA.md`) states which six
   calls answered and includes `cuCtxCreate_v2`, not
   `cuDevicePrimaryCtxRetain`; and it warns that without a handler trace the
   attribution of each answer to `nvidia_rs` is an inference (`:14-17,20-21`).

---

## 7. Gaps that survive this audit

1. **Attribute 115 is unpinned for both families.** The engine chooses
   `cuMemAllocAsync` vs `cuMemAlloc_v2` from it (`src/cuda.rs:54`, cudarc 0.19.10
   `CudaContext::new`), and the two paths differ in free behaviour. Nothing in the
   pinned tree answers it per family. Settle it with the engine's own one-line
   probe on the target card, or by reading the parity suite's printed
   `mempools` value (`tools/cuda_parity_suite.c:705`).
2. **Primary-context retain on GB20x is unproven here.** The suite covers the call
   generically (`tools/cuda_parity_suite.c:2116`), and it is a known historical
   cliff on other families (GA100 fails only `primary_ctx_ok`,
   `docs/PARITY_AND_UNLOCKS.md:21`; TU106 fails it under both drivers,
   `docs/FIELD-REPORT-rtx2060super-tu106-vfio.md:176`). There is no GB20x row with
   that check in this checkout.
3. **Ada's engine path assumes a GSP firmware set the host must supply.** The
   board needs `gsp_ga10x.bin` for the chosen release and — for the 620 ABI path —
   `ucodes_ga10x.bin`; a GB20x board additionally requests
   `nvidia/gb202/gsp/bootloader-580.bin` on both boot paths
   (`docs/GSP_FIRMWARE.md:9-30`, `docs/50-series-notes.md:22-24`). Installing or
   fetching these is an owner action and outside every automated item.
4. **GMCAPI (615/620/621) is AD10x-only.** On GB20x a profile selection is
   rejected or ignored for the GA10x path, so the module stays at 580.178.04
   semantics (`docs/DRIVER_PROFILES.md:56`). Do not read the "620.70.06 default" in
   the support matrix as "the profile path works on GB20x".
5. **ReBAR/BAR1 guidance is internally inconsistent at this pin.**
   `docs/MODULE_PARAMETERS.md:36` and `docs/PARITY_AND_UNLOCKS.md:171` say BAR1
   expansion is on by default (`enable_resizable_bar=1`), while the Ada 4090 row
   still requires "Resizable BAR / BAR1 >= 512 MiB" set by hand and the GB206
   contributor run needed a 16 GiB window (`docs/PARITY_AND_UNLOCKS.md:23`,
   `docs/50-series-notes.md:14`). The engine allocates under 1 MiB, so this is a
   bring-up question, not a correctness one — but a failed bring-up on a closed
   BAR1 would look like a CUDA failure.
6. **Engine-side toolkit floor.** `compute_120` needs NVRTC ≥ 12.8; the engine
   derives the arch from the device and records the toolkit that produced the
   loaded PTX (`src/cuda.rs:59-84`), but nothing asserts a minimum. On an older
   toolkit the failure is a clean NVRTC compile error, not a silent fallback.

---

## 8. What would falsify "covered", and the smallest probe

Ordered by decisiveness, per family:

1. `cuDevicePrimaryCtxRetain` returns non-zero on the target card → the engine
   cannot run at all. On GB20x this is the first thing to measure, because the
   existing GB20x evidence used an explicit context.
2. Attribute 115 answers 1 but `cuMemAllocAsync` fails → every `alloc_zeros` in
   the engine fails with no CPU fallback (`src/cuda.rs:122`).
3. `cuModuleLoadData` on `compute_89` (Ada) or `compute_120` (GB20x) PTX fails with
   200/209/218 → the PTX path is broken for that family; the engine has no cubin
   fallback.
4. A launch succeeds but results fall outside the 1e-5 gate → compute is not
   correct regardless of exit status.
5. Launch or sync hangs → treat as a stop signal, not a retry: nvdriver's own
   guidance is that a failed bring-up can hang the host (`README.md:59-61`, and §8
   of `01-nvdriver-platform.md`).

The smallest probe that closes gaps 1-2 without changing the engine: run the
engine's existing `check-cuda` under `timeout` on the target card, and print
attribute 115 from the parity suite or a five-line cudarc probe first. That is
device work on a **named, owner-scheduled** host — queue item 16 (selector matrix)
and H-series, not an automated item.

---

## 9. Not claimed

No module was built, installed, loaded or unloaded; no device was opened; no
`check-cuda`, CUDA context, kernel, patch or counter read ran; no firmware was
fetched, extracted or installed. No Ada or GB20x compatibility result is claimed
for this repository — only the mapping of what the pinned source implements onto
what the engine calls. No support-matrix percentage is endorsed or recalculated
here, and no evidence from a fork, PR or issue is treated as re-checkable in this
shallow checkout.

The open questions in §7 are the honest state of "Ada/GB20x CUDA path coverage" at
`1980a84`: **code-complete, Ada silicon-verified, GB20x silicon-observed but not
for this engine's primary-context and allocator-branch shape.**
