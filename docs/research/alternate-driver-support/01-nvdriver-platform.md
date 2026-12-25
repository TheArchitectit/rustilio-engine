# nvdriver as a platform for RUSTILIO: compatibility, risk and a first experiment

**Date:** 2026-12-23
**Scope:** read-only investigation. No package installed, no module loaded, no GPU or driver state touched, no nvdriver script executed.
**Reference checkout:** `/tmp/nvdriver-src`, `nvdriver/nvdriver`, HEAD `1980a8461009e68ff6e8e3c843c07d84080b7af6` (`1980a84`, 2026-12-24 04:45:11 +0100, "gpu, rmapi: Turing TLB invalidates with SYS_MEMBAR; evict L2 before GPU-cacheable sysmem free (#1941)"). The clone is shallow: `.git/shallow` contains exactly `1980a84`, `git rev-list --count HEAD` is 1, and no tags or other branches exist in it.
**Host under assessment:** CachyOS, kernel `7.3.9-1-cachyos`, NVIDIA proprietary `580.196.11`, CUDA toolkit `12.9.2`, GPUs `0000:01:00.0` GP102 `10de:1b06` (GeForce GTX 1080 Ti, sm_61) and `0000:03:00.0` GP104 `10de:1b80` (GeForce GTX 1080, sm_61), both VGA display controllers.
**Engine under assessment:** `rustilio-engine` at `research/alternate-driver-support`, CUDA fixture backend via `cudarc 0.19.10` (`driver`, `nvrtc`, `dynamic-loading`, `cuda-12080`).

Evidence labels used throughout:

- **I** — inspected directly in a named file, line or section.
- **M** — measured on this host with the command and result given.
- **D** — inferred by reasoning from inspected or measured facts.
- **U** — unverified; the text says how to verify.

No nvdriver behavior, version or support status below is invented. Where the sources are silent, the text says so.

---

## 1. Bottom line

1. nvdriver is a real, unusually well-documented clean-room replacement for NVIDIA's Linux kernel driver, but at `1980a84` its Pascal row is explicitly **"Partial hardware coverage"** (`README.md:48`), not drop-in support. On this host's exact dies — GP102 and GP104, both sm_61 — no field report against bare `master` proves a CUDA context.
2. The one GP104 CUDA report is a **branch** build (`feat/gp104-gtx1080-gddr5x-qualification`, base `aaeb3499`, module 0.2.0) using **warm handoff** (stock driver initialized the card first) and module parameters that do not exist on `master` (`docs/FIELD-REPORT-gtx-1080-gp104.md:3,17`). `aaeb3499` is absent from this shallow checkout, so the branch claims cannot be re-checked here. `[I: docs/FIELD-REPORT-gtx-1080-gp104.md]`
3. On `master`, both of this host's boards are excluded from nvdriver's own Pascal cold-POST path: GTX 1080 (`0x1b80/0x1ba0/0x1be0`) returns early, and every GP102 is refused (`src/nvidia/src/gpu/vbios_devinit.rs:57,65-72`; `src/nvidia/kernel/devinit_bringup.rs:1918-1926`). The card must already be POSTed by firmware or by stock. `[I]`
4. The engine's CUDA surface is narrow and entirely at the kernel boundary the driver owns: `cuInit`, primary-context retain, `cuMemAlloc`, memset, H2D/D2H, events, a stream, PTX module load, kernel launch and stream sync. It uses no cuBLAS, UVM managed memory, graphs, P2P, NVENC or ECC. That makes a trial cheaper than nvdriver's own parity suite — but **context creation is exactly the step that fails on GP106 on `master`** (`cuDevicePrimaryCtxRetain` → 999, `docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md`). `[I]`
5. The host **cannot build nvdriver's stock-module bridges**: `CONFIG_MODVERSIONS` is unset (`zcat /proc/config.gz | grep MODVERSIONS` → `# CONFIG_MODVERSIONS is not set`). `docs/INSTALL.md` documents this exact failure for "CachyOS or custom Gentoo kernels"; `BUILD_BRIDGES=0` is mandatory here. `[M]`
6. The host has **no 580.178.04 pre-GSP firmware source**: only `/usr/src/nvidia-580.196.11` and `/lib/firmware/nvidia/580.196.11` exist; `/lib/firmware/nvidia-rs` does not. Installing on Pascal therefore needs the 580.178.04 `nv-kernel.o_binary` fetched or extracted first (`README.md` Volta section; `docs/INSTALL.md` firmware section). `[M]`
7. The version model is "580.178.04 semantics plus negotiation". `driver_version=580.196.11` makes the module answer as the host userspace, but it does not add 580.196.11-only RM behavior. The GP104 report against 580.196.11 still logged two unsupported RM controls and left clocks, power and power-limit unwired on `0x1b80`. `[I: docs/FIELD-REPORT-gtx-1080-gp104.md:76,130-134]`
8. Security-wise this is a **root kernel module with DMA, 0666 control/UVM/render nodes, and unprivileged profiling on by default** (`install.sh:597-603`; `kernel-open/nvidia/gpu_owner.c:1207-1210`). It is not appropriate for the shared CI host, and it is disruptive even on the workstation because stock modules must be unloaded.
9. For an FP32 inference engine, **none of nvdriver's feature unlocks matter**. The only performance-relevant findings are negative or neutral: GP104 runs at a fixed ~1733 MHz instead of stock's ~1860 MHz Boost 3.0, GP106 FP32 FMA measured −8.8%, and usable VRAM is 427–436 MiB lower. `[I: docs/FIELD-REPORT-gtx-1080-gp104.md:57-66; docs/p106-090-notes.md]`
10. Recommendation: treat nvdriver as **research-only, VFIO-only, one card at a time**, with the engine's own `check-cuda` as the acceptance gate and an explicit stop list. Do not install it on the workstation desktop or on `build-host`, and do not use `AUTOLOAD=1` anywhere shared. Section 15 is the falsifiable experiment that would change this verdict.

---

## 2. What nvdriver is and is not

### 2.1 The claim

nvdriver builds `nvidia_rs.ko`, which the README describes as "a drop-in replacement for NVIDIA's proprietary kernel driver that runs the **unmodified NVIDIA userspace**: `libcuda.so`, `nvidia-smi`/NVML, NVENC/NVDEC, Vulkan/OpenGL, PyTorch, cuDNN, NCCL and `llama.cpp`" (`README.md:11-13`). The implementation is `#![no_std]` Rust linked into a thin Linux C shim; "the kernel does not need `CONFIG_RUST`" (`README.md:21-23`). `[I]`

That last point is architectural, not marketing. The Rust core is compiled by ordinary `rustc` for `x86_64-unknown-none` with `--crate-type=lib --emit=obj -C relocation-model=static -C code-model=kernel -C no-redzone=yes -C force-frame-pointers=yes` (`utils.mk:89-97`), then Kbuild treats the resulting object as an ordinary prebuilt object: `kernel-open/Kbuild` copies `nvidia/nv-rust.o_binary` to `nvidia/rust-core.o` and links it into `nvidia_rs.o`. No kernel Rust support, no `rustc`-as-Kbuild-compiler, no `CONFIG_RUST`. `[I]`

### 2.2 What it concretely is

- **Four standalone kernel modules** built from this tree: `nvidia_rs.ko` (with UVM built in), `nvidia_rs_modeset.ko`, `nvidia_rs_drm.ko`, `nvidia_rs_peermem.ko` (`kernel-open/Kbuild:2-10`; `dkms.conf:4-18`). `[I]`
- **Two optional bridge modules** for NVIDIA's stock modules: `nvidia_rs_uvm_bridge.ko` and `nvidia_rs_modeset_bridge.ko` (`README.md` "Bridges for the stock modules"; `kernel-open/uvm_bridge/`, `kernel-open/modeset_bridge/`). `[I]`
- **A large Rust implementation**: 866 `.rs` files under `src/`, of which 739 are under `src/nvidia/src` and 96 under `src/nvidia/kernel` (`find src -name '*.rs' | wc -l`; directory counts). `[M]`
- **A generated RM API surface**: `src/nvidia/src/rmapi/control_table.rs:34` declares `pub static METHODS: [ControlMethod; 2107]`, generated from the 580.178.04 RM API dossier. `[I]`
- **A UVM ioctl surface of 73 routes**: `src/nvidia/src/uvm/ioctl.rs:158` (`ROUTES: [Route; 45]`) plus `:302` (`EXT_ROUTES: [Route; 28]`), with the caveat at `:299` that only seven tools-node commands are dispatched under the 580 interface. `[I]`
- **68 module parameters** (`grep -c 'module_param(' kernel-open/nvidia/*.c` → 68), from `pci_target`, `runtime_engines`, `driver_version`, `ga10x_gsp`, `ga10x_gsp_rm` down to `v100_hbm_ndiv`, `gddr5x_timing_profile`, `pascal_cold_post_unverified`, `unpriv_profiling` and `disable_ecc`. `[M/I]`
- **A pre-1.0 package**: `dkms.conf:2` says `PACKAGE_VERSION="0.4.0"`, while the Rust workspace is `0.1.0` (`Cargo.toml`, `src/nvidia/Cargo.toml`) and `version.mk` says `PROJECT_VERSION := 0.1.0`, `REFERENCE_DRIVER_VERSION := 580.178.04`. `releasing.md` says the dkms version is the release version and crate versions are independent. `[I]`

### 2.3 What it is not

- **Not nouveau.** Nouveau is a reverse-engineered DRM driver with its own userspace stack. nvdriver reimplements NVIDIA's RM control surface so that NVIDIA's own `libcuda.so` runs unchanged. `[I: README.md; CONTRIBUTING.md:1-6]`
- **Not a userspace replacement.** It ships no `libcuda`, no NVML, no NVRTC, no PTX JIT and no CUDA libraries. The README requires "The NVIDIA userspace of the driver release you run (`libcuda.so`, `nvidia-smi`, ...)" (`README.md:78-80`). `[I]`
- **Not kernel-Rust.** See §2.1. `[I]`
- **Not a stable ABI.** It matches one reference release and a few driver profiles; module parameters and field reports are tied to commits and branches. The GP104 report's exact load line does not load on `master` (§4.5). `[I/D]`
- **Not fully clean-room in the strictest legal sense.** The RM logic is derived by REA; but `abi/mmu/` contains NVIDIA's MIT-licensed UVM MMU C sources (`abi/mmu/provenance.json` lists `uvm_pascal_mmu.c`, `uvm_maxwell_mmu.c`, etc. with SHA-256), and `src/nvidia/src/gpu/ucode/` contains MIT-licensed boot ucode extracted from NVIDIA's open-kernel tag (`licenses/gsp-booter-tu10x-mit.txt`). `NOTICE.txt` says NVIDIA class headers "retain their original copyright notices in the evidence tree. They are not copied into this project." The distinction matters for licence review, not for runtime compatibility. `[I]`
- **Not a hardened multi-tenant driver.** Its defaults are tuned for a single-owner workstation (0666 nodes, unprivileged profiling, unlimited NVENC), not for a shared host (§8). `[I]`

---

## 3. Architecture

### 3.1 Two boot paths in one module

nvdriver has two materially different execution models selected by architecture:

| Family | Path | Who initializes the engines | Firmware |
|---|---|---|---|
| Maxwell 1/2, Pascal, Volta | pre-GSP, native Rust | Rust does device init, MMU, FIFO, GR, ACR/FECS/GPCCS, PMU and page tables directly | pre-GSP packs (`gm20x.fw`, `gp100.fw`, `gp10x.fw`, `gv100.fw`), extracted from the installed 580.178.04 object |
| Turing, Ampere, Ada, Hopper, Blackwell, Rubin | GSP-RM | NVIDIA's signed GSP-RM firmware runs on the GPU's embedded processor; Rust implements the transport, RPC and object model, and proxies or answers RM controls | `gsp_tu10x.bin` / `gsp_ga10x.bin`, copied from the stock package or a retained store |

The README puts the split at `README.md:21-23`; the matrix's "Boot Path" column repeats it per family (`docs/PARITY_AND_UNLOCKS.md:9-30`). For this host, only the pre-GSP row matters: Pascal never boots GSP-RM in nvdriver. `[I]`

### 3.2 Pre-GSP: what "native Rust" actually does

The pre-GSP open path is `boot_maxwell_pascal_pre_gsp_inner` in `src/nvidia/kernel/adapter_start.rs` (the function around `:2740-3075`). The sequence visible there is:

1. Request the legacy firmware pack (`LoadedPack::request_legacy`, `adapter_start.rs:2743-2767`) and log a bring-up note with the record count.
2. Size VRAM (3-tier probe; for GP104/GP106/GP107/GP108 runtime it may run GP104 Devinit first, `adapter_start.rs:2776-2800`).
3. Admit capacity; clamp any `vram_limit_mb` (`adapter_start.rs:2802-2830`).
4. Lock BAR0 and run the ACR bootstrap plan: WPR1 bounds query, then HS-Falcon ACR execution when the pack is installed (`adapter_start.rs:2940-2975`).
5. PMU PRI engine reset (`0x10a3c0` plus readbacks) on GP102..GP108 (`adapter_start.rs:2977-2985`).
6. Pascal single-queue replayable fault interrupt (`0xb069`; `adapter_start.rs:2987-2994`).
7. FECS golden-context size discovery (`FECS_METHOD_DISCOVER_IMAGE_SIZE = 0x10`; `adapter_start.rs:2996-3004`).
8. With `runtime_engines=1`, activate the legacy runtime (`rmapi_node::activate_legacy_runtime`, `adapter_start.rs:3040-3072`), which builds channels, TSGs, page tables, USERD and telemetry in Rust (`src/nvidia/kernel/rmapi_engine.rs:8751+`).

The exact hardware support behind each step is chip-specific. GP100 starts neither FECS nor GPCCS, so `no_compute_log` returns a message saying CUDA does not run on GP100 yet (`src/nvidia/src/gpu/legacy_hal.rs:190-216`). GP10x has ACR bundles and a runtime path; whether it reaches working CUDA on `master` is the open question in §4. `[I]`

### 3.3 RM control: the compatibility contract

NVIDIA userspace does not call "CUDA syscalls". `libcuda.so` opens `/dev/nvidiactl` and `/dev/nvidiaN`, then issues `NV_ESC_RM_*` ioctls. The most important are `NV_ESC_RM_CONTROL` (a class/method/parameter block), `NV_ESC_RM_ALLOC`, `NV_ESC_RM_MAP_MEMORY`, `NV_ESC_RM_UNMAP_MEMORY`, and the version-negotiation escapes. nvdriver implements the escape layer (`src/nvidia/src/rmapi/escape.rs`), a server that resolves the target object and its class ancestry (`src/nvidia/src/rmapi/server.rs`, 2,864 lines), and 2,107 generated control methods (`control_table.rs:34`). Unsupported commands return `NV_ERR_NOT_SUPPORTED` (`0x56`) **before any handler runs**, which is why a `0x56` can mean either "not implemented for this class" or "sent to an object whose class does not own it" — the bring-up guide explains how to distinguish them (`docs/GPU_BRINGUP_GUIDE.md`, "Decoding Common `bringup note` & RM Control Logs"). `[I]`

The 2,107 figure is the code's array length. The prose documentation is internally inconsistent: `docs/GPU_SUPPORT_MATRIX.md:78` says `2,107/2,107`, while `docs/PARITY_AND_UNLOCKS.md` says `2,096/2,096`. At `1980a84` the generated array is authoritative: 2,107. `[I/M]`

### 3.4 UVM: memory management as a second contract

CUDA's unified memory, `cudaMallocManaged`, HMM/SVA and the UVM fault path go through `/dev/nvidia-uvm`. nvdriver builds UVM into `nvidia_rs.ko` and exposes `/dev/nvidia-rs-uvm` (`kernel-open/nvidia/uvm_node.c:1645`, `.name = "nvidia-rs-uvm"`). The ioctl table is 45 primary routes plus 28 extended routes (`src/nvidia/src/uvm/ioctl.rs:158,302`). The module also exports 73 RM GPU entry points (`src/nvidia/src/uvm/gpu_ops.rs:941-943`, `ENTRY_POINTS: [(&str, &str, Needs); 73]`). `[I]`

For NVIDIA's stock `nvidia-uvm.ko`, the separate `nvidia_rs_uvm_bridge.ko` exports the `nvUvmInterface*` symbols with the release's prototypes and `CONFIG_MODVERSIONS` CRCs and forwards them into the Rust state machine (`kernel-open/uvm_bridge/uvm_bridge.c:1-6`). The export count is also inconsistent in-tree: `grep -c EXPORT_SYMBOL` is 82, the file header says "all 76", and `docs/PARITY_AND_UNLOCKS.md` says "76/76 + 5 R620 = 81". Treat the precise symbol count as version-dependent and verify with `nm` on the built `.ko` rather than from prose. `[M/I]`

### 3.5 Page tables

nvdriver carries per-architecture MMU code under `abi/mmu/`: `maxwell_mmu.c` (V1), `pascal_mmu.c`, `volta_mmu.c`, `turing_mmu.c`, `ampere_mmu.c` (V2), `hopper_mmu.c`, `blackwell_mmu.c` (V3). The Pascal header comment gives the exact mapping (`abi/mmu/pascal_mmu.c:26-32`):

```text
UVM depth   HW level                            VA bits
0           PDE3                                48:47
1           PDE2                                46:38
2           PDE1                                37:29
3           PDE0 (dual 64k/4k PDE, or 2M PTE)   28:21
4           PTE_64K / PTE_4K                    20:16 / 20:12
```

That is the 5-level V2 format used by Pascal. The Rust side selects it through `ArchFamily::Pascal → MmuFormat::Ver2` (`src/nvidia/src/gpu/chip_arch.rs:205`). For the engine this matters only indirectly: `cuMemAlloc` and `cuMemcpyHtoD` need the driver to build and update these tables correctly; a page-table bug appears as a data corruption or a GPU fault, not a clean error. `[I/D]`

### 3.6 Firmware and the GSP-RM protocol

For GSP-RM parts, the GPU runs NVIDIA's signed firmware. nvdriver implements two protocol generations (`docs/DRIVER_PROFILES.md:1-20`):

- **580.178.04**: classic queue framing with checksums, `GET_GSP_STATIC_INFO`, the 580 RM API.
- **615.71.09 / 620.x (GMCAPI)**: MCTP/NVDM queue elements with register-held counters, `GSP_INIT` carrying NVKV system/static info, `EXEC_HS_BINARY`, the release's own RM API and UVM interface.

The GMCAPI procedure is written once (`gpu/gsp_gmc.rs` 2,606 lines, `gpu/msgq_gmc.rs` 712 lines) and a **driver profile** supplies release-specific tables, keys, class databases and oracle vectors (`src/nvidia/src/profile/v615_71_09`, `v620_85_02`, `v621_73_03`). Profiles live side by side; selecting `ga10x_gsp_rm=<release>` changes the RM interface of the whole module, and GMCAPI profiles boot AD10x only. `[I]`

For Pascal none of this is used. The pre-GSP firmware packs are not GSP-RM: they are ACR/HS images and microcode records extracted from the stock kernel object. The installer and the NixOS instructions both say so (`docs/INSTALL.md` Step 4, "For pre-GSP GPUs ... extract the firmware packs ... from the matching NVIDIA 580.178.04 `nv-kernel.o_binary`"). `[I]`

### 3.7 Companion modules, bridges and device model

`nvidia_rs.ko` owns the GPU and PCI function. `nvidia_rs_modeset.ko` exposes `/dev/nvidia-rs-modeset`; `nvidia_rs_drm.ko` is a DRM/KMS driver exposing `cardN`/`renderDN`; `nvidia_rs_peermem.ko` is the GPUDirect-RDMA peer-memory bridge. The two bridge modules let NVIDIA's own `nvidia-modeset.ko`/`nvidia-drm.ko` or `nvidia-uvm.ko` run on top instead. `[I: README.md; kernel-open/*/]`

The device names are deliberately different from stock: `/dev/nvidia-rs-rmapi-ctl`, `/dev/nvidia-rs-rmapi-gpu<minor>`, `/dev/nvidia-rs-uvm`, `/dev/nvidia-rs-modeset`, plus a 0600 diagnostic node. The driver publishes **no PCI modalias table** — `kernel-open/nvidia/pci_driver.c:1294` says "No MODULE_DEVICE_TABLE: do not autoload/compete for devices by product list" — so udev will not autoload it; it must be loaded by name (`modules-load.d`, `insmod`, or `modprobe nvidia_rs`). `[I]` <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->

Because stock `libcuda`/NVML insist on `/sys/module/nvidia/initstate == "live"` and `/sys/module/nvidia_uvm/initstate`, nvdriver either owns the major-195 nodes (via `compat_chardev_major=1` or the Stage 1 scripts) and presents those sysfs names itself, or the workload runs inside `tools/rmapi_namespace_launcher.py`, which bind-mounts `/sys/module/nvidia_rs` over `/sys/module/nvidia` and stages `/dev/nvidia*` nodes (`docs/INSTALL.md` Troubleshooting). This is the single most important operational difference from stock. `[I]`

The runtime engine is a parked kernel thread per GPU (`nvidia_rs_rtN`), documented in `docs/RUNTIME_KTHREAD_STATES.md`; the bring-up guide warns that a parked thread is not a wedge, and that closing the session fd does not stop it — the unbind is the stop request (`docs/GPU_BRINGUP_GUIDE.md`, Stage 3b). `[I]`

---

## 4. GPU family support, with Pascal in detail

### 4.1 Family matrix (support claims, not this engine's needs)

Percentages below are nvdriver's own dial values from `docs/GPU_SUPPORT_MATRIX.md`; "silicon" means a named physical card ran the named workload.

| Family | Path | Core | CUDA | Graphics | Display | Strongest evidence |
|---|---|:---:|:---:|:---:|:---:|---|
| Volta GV100 | pre-GSP | 100% | 100% | 25% offline | n/a | Tesla V100 0-diff vs stock 580.178.04; Quadro GV100 live; Titan V untested |
| Turing TU10x/TU11x | GSP-RM | 50–75% | 25–75% | 25% offline | 25% offline | RTX 2060, GTX 1650, CMP 50HX on silicon; TU104 bring-up only |
| Ampere GA10x/GA100 | GSP-RM | 75% | 75% | 25–75% | 25–75% | RTX A4500, 3090, 3080 Ti, A100 in VFIO |
| Ada AD10x | GSP-RM | 75% | 75% | 75% | 75% | RTX 4060 full stack; RTX 4090 community |
| Blackwell 2 GB20x | GSP-RM | 75% | 75% | 50% | 50% | RTX 5060 Ti, RTX PRO 6000 |
| Blackwell 1 / Hopper / Rubin | GSP-RM | 25% offline | 25% offline | — | n/a | No silicon |
| **Pascal GP10x** | **pre-GSP** | **50–75%** | **50–75%** | **not started** | **not started** | **branch reports, see below** |
| Maxwell 1/2 | pre-GSP | 50% | 25–50% | not started | not started | GTX 750 Ti branch, Tesla M40 branch |
| Kepler GK10x | pre-GSP | fail-closed | — | — | — | First open `-EOPNOTSUPP` |

Sources: `docs/GPU_SUPPORT_MATRIX.md` rows; `docs/PARITY_AND_UNLOCKS.md:9-30`. `[I]`

### 4.2 Pascal rows are product-based, not die-based

The matrix gives **different Pascal status to different products on the same die**:

| Row | Dies | Core | CUDA | Notes |
|---|---|:---:|:---:|---|
| Tesla P100 | GP100 | 75% | 75% | 2×/4× P100 live: `nvidia-smi`, HBM2 overclock, 27B llama.cpp token-for-token vs stock |
| Tesla P40 / P6 / P4 | GP102 / GP104 | 50% | 50% | P40 `nvidia-smi` live; P4 stages 0–9; P4 CUDA only on draft #897 |
| Quadro Pascal & TITAN | GP100–GP107 | 75% | 75% | P2000 Mobile live; GP102/104/106 runtime on #358/#545 |
| GeForce GTX 10 | GP102–GP108 | 75% | 75% | GTX 1080 Ti, 1070 Ti, 1070, 1080, 1050 Ti named |
| Pascal Mining | GP102–GP106 | 75% | 75% | P106-100 live; P106-090 recent branch |

So a GTX 1080 Ti (GP102) is claimed at 75% under "GeForce GTX 10", while a Tesla P40 (same GP102) is claimed at 50%. A P4 (GP104) is 50%, a GTX 1080 (GP104) is 75%. "Partial hardware coverage" therefore cannot be converted into one number for "GP104"; it depends on board, VBIOS, branch and workload. `[I/D]`

### 4.3 What "partial hardware coverage" concretely means on Pascal

It means five separate gaps, all visible in code or reports:

1. **No display / graphics.** The Pascal Graphics and Display cells are blank (not started) and the README says "there is no output on Pascal" (`README.md:279`, issues #1253, #747, #1449). For a headless compute engine this gap is irrelevant, but it means nvdriver cannot replace the driver on the workstation desktop. `[I]`
2. **Cold POST is refused on the exact host boards.** `is_gtx_1080()` matches `0x1b80`, `0x1ba0`, `0x1be0` and returns early (`vbios_devinit.rs:57,71-72`; `devinit_bringup.rs:1918-1920`); `cold_post_admitted()` also refuses every `PascalDevinitChip::Gp102` (`vbios_devinit.rs:65-67`). The module parameter text confirms "GP102 and GTX 1080 remain refused" (`docs/MODULE_PARAMETERS.md:30`). A card whose VBIOS/firmware has not POSTed it cannot be cold-POSTed by nvdriver alone. `[I]`
3. **CUDA coverage is die- and branch-dependent.** GP100 has no compute at all (`no_compute_log`, `legacy_hal.rs:200-216`). On bare `master` (`2294243b`, not in this checkout), a GTX 1060 3GB reaches `nvidia-smi` but `cuDevicePrimaryCtxRetain` fails with 999 (`docs/GPU_SUPPORT_MATRIX.md:73`). The GP106M report reproduces a 999 at the same call with `RM_CONTROL cmd=0xa06c0101 status=0x65` and SEC2 ACR `MAILBOX0=0x29`, and explicitly says the cause is not isolated (`docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md`). `[I]`
4. **Telemetry and clocks are partial.** On GTX 1080, `power1_average`, `power1_cap`, `temp1_max`, `temp1_crit` and `pstate` return `-ENODATA`, and `nvidia-smi` shows placeholder clock/power values, because INA3221 PMGR telemetry is gated behind `gp104_boost3_in_scope` and `0x1b80` is not in scope (`docs/FIELD-REPORT-gtx-1080-gp104.md:70-76`). The card runs at a fixed rated boost (1733 MHz) instead of stock Boost 3.0 (1860 MHz observed). `[I]`
5. **Usable VRAM is lower.** 7680 MiB vs 8107 MiB under stock on GTX 1080 (−427 MiB), and 5632 MiB vs 6068 MiB on P106-090 (−436 MiB); the P106 note attributes it to `legacy_vram_window()` subtracting 512 MiB instead of stock's 75.9375 MiB reserve, fixed in #2476 but not re-measured (`docs/FIELD-REPORT-gtx-1080-gp104.md:43-53`; `docs/p106-090-notes.md`). `[I]`

### 4.4 What the GP104 field report proves — and what it does not

The report (`docs/FIELD-REPORT-gtx-1080-gp104.md`) is the closest evidence to this host's GP104:

- **Proves**, on a physical GTX 1080 FE (`10de:1b80`, 8 GiB GDDR5X, VBIOS `86.04.17.00.01`), Arch kernel `7.3.7`, userspace `580.196.11`, branch `feat/gp104-gtx1080-gddr5x-qualification` at base `aaeb3499`, module 0.2.0, with **warm handoff**:
  - signed-PMU CUDA runtime, `nvidia-smi`/NVML, `hwmon`, a 7168 MiB × 3 GDDR5X silent-data-corruption gate with 0 bit flips, and `llama-bench` parity;
  - CUDA transcript diff vs stock: 610 stock steps vs 614 nvdriver, **0 missing steps, 0 status mismatches**, four extra `status=0` alloc/control steps;
  - clean rollback to stock `580.196.11` with `nvidia-smi -L` and `cuda_basic.py` passing.
- **Does not prove**:
  - that it works on `master` — the report says the branch is "107 commits ahead / 634 commits behind `origin/master` (`ac1dd0bb`)" and lacks the v0.3.2 security fixes (`2294243b`);
  - that the load line works on `master`: no module parameter named `gp104_runtime_boost` or `gp107_pmu_runtime_clock_control` exists in this checkout, and `gp10x_mclk_p0` appears only as a doc-comment reference in `src/nvidia/src/gpu/gp106_mclk.rs:13` with no module definition or parameter (`grep -rl` over `src`/`kernel-open` finds no definition; `gp10x_boost3`, `gp104_boost3_in_scope` and `try_gp107_signed_runtime_with_pcie` are absent entirely). The Linux module loader rejects unknown parameters, so that exact command line cannot be reproduced on `1980a84`. `[M]`
  - cold boot: the method explicitly prepares the card with stock before each arm;
  - the engine's call pattern: it used `cuda_basic.py` and `llama.cpp`, not `cudarc`, and the engine adds event tracking and `cuMemAlloc` patterns the report did not measure;
  - display, graphics, suspend/resume, or multi-GPU.

### 4.5 What the GP102 evidence proves

The 1080 Ti is GP102 `10de:1b06`. The matrix cites live CUDA runtime on GP102 GTX 1080 Ti from #545/#411/#476/#530, with Boost 3.0 1961 MHz and GDDR5X 5505 MHz (`docs/GPU_SUPPORT_MATRIX.md:43`). Those are branch/PR results, mostly against 580.178.04, and the PR numbers are not in this shallow checkout. The only GP102 document physically present is `docs/FIELD-REPORT-tesla-p40-dual-gp102.md` (Tesla P40, a different board/VBIOS) and stock-reference HDMI audio notes. There is **no GP102 GeForce field report in this checkout** and no 580.196.11 GP102 transcript. `[I/U: verify against the PR branches named in the matrix, which are not fetched here]`

For this host, that means: the 1080 Ti is the card with the *older* and *less directly applicable* evidence, while the 1080 is the card with the *newer but branch-only* evidence. Neither is a master-verified, 580.196.11-verified, engine-shaped result.

### 4.6 This host's exact boards

Measured:

```text
$ lspci -nn | grep -i nvidia
0000:01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GP102 [GeForce GTX 1080 Ti] [10de:1b06] (rev a1)
0000:01:00.1 Audio device [0403]: NVIDIA Corporation GP102 HDMI Audio Controller [10de:10ef] (rev a1)
0000:03:00.0 VGA compatible controller [0300]: NVIDIA Corporation GP104 [GeForce GTX 1080] [10de:1b80] (rev a1)
0000:03:00.1 Audio device [0403]: NVIDIA Corporation GP104 High Definition Audio Controller [10de:10f0] (rev a1)
```

Both are VGA display controllers, so `install.sh` would default `LOAD_DESKTOP_KMS=1` (`install.sh:27-45`: only an all-headless 3D-controller host flips it to 0). Replacing the driver therefore means taking the desktop away, not just the compute device. `[M/I]`

---

## 5. Release and version model

### 5.1 The baseline and the profiles

| Item | Value | Source |
|---|---|---|
| Reference release | `580.178.04` | `version.mk`; `README.md:21-26` |
| Package version | `0.4.0` | `dkms.conf:2` |
| Rust workspace | `0.1.0` | `Cargo.toml` |
| Driver profiles | `615.71.09`, `620.85.02`, `621.73.03` | `src/nvidia/src/profile/` |
| GSP-RM default for GA10x | 580.178.04 path (`ga10x_gsp=1`, `ga10x_gsp_rm=580`) | `docs/MODULE_PARAMETERS.md:47` |
| GSP-RM default for Blackwell 2 | 620.70.06 MCTP/NVDM | `docs/PARITY_AND_UNLOCKS.md` Blackwell 2 row |

`580.178.04` is not just a version string: the 2,107 RM methods, the 73 UVM routes, the MMU formats and the 580 GSP queue framing are all derived from that release. The profiles add the GMCAPI generation (615.71.09 and later) as a second, separately generated interface. A profile "sets the RM API interface of the whole module, as a stock driver serves one release" and boots only AD10x on the GMCAPI path (`docs/DRIVER_PROFILES.md`, "Selecting a profile"). `[I]`

### 5.2 Interaction with the host's 580.196.11 userspace

The host runs `580.196.11` (`/proc/driver/nvidia/version`; `modinfo -F version nvidia`; `libcuda.so.580.196.11`). nvdriver's documented mechanism is:

- `driver_version=<ver>` selects the version the module reports and negotiates; `driver_version=auto` with `strict_version_check=0` (the defaults) lets each open file keep the version it negotiates, with a shared fallback that tracks the most recent negotiation (`docs/MODULE_PARAMETERS.md:44-46`).
- Other `580.x` releases are "Supported via `driver_version=<ver>`" so userspace version checks match (`docs/GPU_BRINGUP_GUIDE.md`, "Driver Versions, ABI & Firmware").
- Mixed userspace can break: running a 620-series `nvidia-smi` can change the version a later 580 CUDA process sees and make `cuInit` fail with 803; pin `driver_version` to avoid it (`docs/MODULE_PARAMETERS.md:44-46`, #1581). `[I]`

What this does **not** mean is that nvdriver implements 580.196.11-specific RM controls. The implementation is 580.178.04 semantics. The GP104 report against 580.196.11 is the best evidence that the delta is small for basic CUDA: 0 missing/0 mismatched steps, two unsupported controls (`0x2080a613`, `0x2080012f`, both `0x56`), no Xid and no DMAR fault (`docs/FIELD-REPORT-gtx-1080-gp104.md:130-134`). Those two controls are likely telemetry/clock related, which matches the `-ENODATA` and placeholder readings on `0x1b80`; the report does not decode them. `[I/D]`

The brief said the host has "CUDA 13.0". Measured, it does not:

```text
$ nvcc --version
Cuda compilation tools, release 12.9, V12.9.86
$ pacman -Q cuda-12.9
cuda-12.9 12.9.2-1
$ ls -l /opt/cuda/lib64/libnvrtc.so.12
libnvrtc.so.12 -> libnvrtc.so.12.9.86
```

CUDA 13.0 is not installed at `/opt/cuda` or `/usr/local/cuda`. The engine's docs ask for "CUDA 12.8 Update 1 NVRTC"; 12.9 is a later minor and its NVRTC advertises `-arch=compute_61` (`strings /opt/cuda/lib64/libnvrtc.so.12.9.86 | grep compute_61`). Whether 12.9-emitted PTX is accepted by the 580.196.11 JIT on sm_61 is unverified until a GPU run; the driver branch supports Pascal, so it is expected to work, but that is an inference, not a measurement. `[M/D/U]`

### 5.3 What "stock 580/620 CUDA compatibility" requires from libcuda

The kernel module cannot make CUDA work by itself, and userspace cannot work without the kernel. The split is:

| Requirement | Owner | nvdriver mechanism |
|---|---|---|
| `cuInit`, device enumeration, version negotiation | libcuda front end + kernel | `/dev/nvidiactl` + `NV_ESC_CHECK_VERSION_STR` + RM controls |
| `/sys/module/nvidia/initstate == live` | kernel | real module name, or a sysfs link when it owns major 195, or a mount namespace |
| `/sys/module/nvidia_uvm/initstate` | kernel | `uvm_sysfs_compat` link to `nvidia_rs`, or the namespace launcher |
| Context creation (`cuDevicePrimaryCtxRetain`, `cuCtxCreate`) | kernel | RM alloc/control for context, channel, TSG, GR context |
| Memory allocation (`cuMemAlloc`, `cuMemFree`) | kernel | RM alloc + MMU map, or UVM for managed |
| Copies (`cuMemcpyHtoD/DtoH`) | kernel | copy engine or GR; DMA mappings |
| PTX JIT | **userspace** `libnvidia-ptxjitcompiler` | none |
| Module load (`cuModuleLoadData`) | kernel after JIT | RM alloc/map of code memory; GR context |
| Kernel launch, stream sync, events | kernel | channel pushbuffer, doorbell, semaphores, interrupts |
| NVML / `nvidia-smi` | userspace + kernel | NVML ioctls, `/proc/driver/nvidia/*`, hwmon, RM telemetry |

This is why "runs unmodified userspace" is a kernel-interface claim, not a claim that nvdriver reimplements CUDA. `[I/D]`

---

## 6. Kernel and toolchain requirements

### 6.1 Rust and object model

| Requirement | Value | Source |
|---|---|---|
| Toolchain | `1.100.0` | `rust-toolchain.toml` |
| Kernel target | `x86_64-unknown-none` (or `aarch64-unknown-none`) | `rust-toolchain.toml`; `utils.mk:42,89` |
| Kernel Rust support | not required (`CONFIG_RUST` unused) | `README.md:21-23`; `kernel-open/Kbuild` |
| Unstable flags | `RUSTC_BOOTSTRAP=1` exported for `-Z cf-protection=branch`, `-Z function-return=thunk-extern`, `-Z retpoline-external-thunk` | `utils.mk:98-132` |
| Module hygiene | 0 GOT relocations, 0 `memcpy`/`memset`/`memmove`, 0 SIMD/x87, stack ≤ 1024 B, unwind-free | `CONTRIBUTING.md`; `tools/check_kernel_module.py` |

The engine's own `1.100.1` is unrelated; nvdriver's build selects its pinned toolchain via rustup when `make` runs in the repository root (`utils.mk:31-35`). `[I]`

### 6.2 Kernel versions and Arch/CachyOS specifics

`docs/KERNEL_COMPAT.md:3` claims support across "Linux 5.15 through 7.4+". It contains explicit guards for 7.3-era changes that matter to this host:

- `screen_info` no longer exported on 7.3; the shim uses `sysfb_primary_display.screen` when available (`KERNEL_COMPAT.md` version-guard table).
- `struct drm_atomic_state` → `struct drm_atomic_commit` in atomic callbacks (seen in 7.3), and `.reset` → `.atomic_create_state` (7.3 added, 7.4 removed) (`KERNEL_COMPAT.md:50-51`).
- `init_task.fs` → `userspace_init_fs`; from 7.3 a relative `firmware_class.path` resolves from userspace init's working directory (`KERNEL_COMPAT.md:66`).
- `file->f_count` → `get_file_active()` (6.8+, required on 6.12+) (`KERNEL_COMPAT.md:69`).
- `utils.mk:8-14` auto-detects `CONFIG_CC_IS_CLANG=y` and exports `LLVM=1`, because a clang-built kernel hands clang-only flags to external module builds. This host is exactly that case. `[I]`

Measured host configuration:

```text
$ zcat /proc/config.gz | grep -E 'CC_IS_CLANG|MODVERSIONS|X86_KERNEL_IBT|MITIGATION_(RETHUNK|RETPOLINE|SLS)|CALL_PADDING|DEBUG_INFO_BTF|MODULE_SIG|SECURITY_LOCKDOWN|STRICT_KERNEL_RWX'
CONFIG_CALL_PADDING=y
CONFIG_CC_IS_CLANG=y
CONFIG_DEBUG_INFO_BTF=y
CONFIG_MITIGATION_RETHUNK=y
CONFIG_MITIGATION_RETPOLINE=y
CONFIG_MITIGATION_SLS=y
CONFIG_MODULE_SIG=y
# CONFIG_MODULE_SIG_FORCE is not set
CONFIG_SECURITY_LOCKDOWN_LSM=y
CONFIG_STRICT_KERNEL_RWX=y
CONFIG_X86_KERNEL_IBT=y
# CONFIG_MODVERSIONS is not set
```

So the build will use clang/LLD (`LLVM=1` auto), emit ENDBR64 and retpolines/rethunks to satisfy IBT and objtool, and strip Rust DWARF for BTF (`kernel-open/Kbuild:11-30`). `[M/I]`

The absence of `CONFIG_MODVERSIONS` is the single most consequential host-specific fact after the GPU model. `docs/INSTALL.md` states the consequence directly: "Some custom kernels (such as CachyOS or custom Gentoo kernels) disable `CONFIG_MODVERSIONS`" and the bridge build fails with `modprobe: FATAL: could not get modversions ... No data available`; the fix is `BUILD_BRIDGES=0 ./install.sh` to use `nvidia_rs.ko`'s built-in UVM. `[M/I]`

### 6.3 DKMS versus `make modules`

`dkms.conf` builds all four modules with `make KERNEL_UNAME=${kernelver} KERNEL_SOURCES=${kernel_source_dir} modules` and `AUTOINSTALL="yes"`. It is packaged as `nvdriver-dkms` (`packaging/debian/control`) and the Arch packaging directory carries a firmware hook and a dev udev rule. DKMS is convenient for kernel upgrades but it will hit the same `MODVERSIONS` limit only if the bridge targets are included; `dkms.conf` lists only the four standalone modules, not the bridges. `[I]`

`make modules` builds `nvidia_rs.ko` only and runs `tools/check_kernel_module.py` (`Makefile:8-14`). `make modules_install` refuses to install outside an explicit `INSTALL_MOD_PATH` staging directory (`Makefile:31-35`), which is a deliberate safety property: the project "must never replace the working driver" via that target. The real installer is `install.sh`, which unloads and replaces live modules. `[I]`

---

## 7. Install, firmware, Secure Boot, initramfs, autoload, parameters and rollback

### 7.1 What `install.sh` does

In order (`install.sh` header and body):

1. Requires `KREL == uname -r`; refuses to stage for another kernel (`install.sh:9-15`).
2. Builds modules first, so a build failure leaves the running driver untouched (`install.sh:1-6`; `README.md` upgrade section).
3. Signs modules if Secure Boot is detected via `mokutil --sb-state` (`install.sh:19-20,146`).
4. Extracts pre-GSP firmware packs from `/usr/src/nvidia-srv-580.178.04/` or `/usr/src/nvidia-580.178.04/` and copies GSP blobs to `/lib/firmware/nvidia/` (`docs/INSTALL.md` Step 4; `install.sh` firmware section).
5. Installs modules to `/lib/modules/$(uname -r)/updates/nvdriver`, writes `/etc/modprobe.d/nvdriver.conf`, udev rules, `nvdriver-devnodes.service`, and loads `nvidia_rs`.
6. `AUTOLOAD=0` by default: options only, no stock blacklist, so a reboot returns to stock. `AUTOLOAD=1` writes the blacklist and `modules-load.d` entry (`install.sh:116-135,520-560`).

Default module arguments are `runtime_engines=1 pci_target=*` (`install.sh:134`), with `nvidia_rs_drm modeset=1` when a display controller is present and the DRM module was built. `[I]`

### 7.2 Firmware

There are two unrelated firmware stories:

- **Pre-GSP (this host):** `gp10x.fw` (and `gm20x.fw`, `gp100.fw`, `gv100.fw`) is extracted from the installed stock 580.178.04 `nv-kernel.o_binary` by `tools/extract_gv100_firmware.py`, with a built-in SHA-256 check. If the host has a different stock version, the README says to fetch the 580.178.04 object first with `sh tools/fetch_580_kernel_object.sh` (`README.md` Volta section; `docs/INSTALL.md` NixOS section). The packs are stored under `/lib/firmware/nvidia-rs/580.178.04/`. `[I]`
- **GSP-RM (not this host's Pascal):** `gsp_tu10x.bin` / `gsp_ga10x.bin`, copied from the stock package or installed from the separate `nvdriver-firmware` releases into `/usr/lib/firmware/nvdriver/<release>/`; the adapter prefers the stock name and falls back to the retained store only on `-ENOENT` (`docs/GSP_FIRMWARE.md`). `[I]`

Measured on this host: `/usr/src/nvidia-580.196.11` exists, `/usr/src/nvidia-580.178.04` does not; `/lib/firmware/nvidia/580.196.11` has GSP images; `/lib/firmware/nvidia-rs` does not exist. Therefore a Pascal install here requires an out-of-band 580.178.04 object (network fetch or extracted `.run`) before `install.sh` can extract `gp10x.fw`. `[M]`

### 7.3 Secure Boot and MOK

The installer signs with `/var/lib/shim-signed/mok/MOK.{priv,der}` or `MOK_PRIV`/`MOK_DER`, and refuses to proceed safely if `mokutil --sb-state` fails: `docs/INSTALL.md` says a failed check is treated as Secure Boot disabled, which would skip signing and leave unsigned modules rejected by a Secure Boot kernel. Measured here: Secure Boot is **off** (`SecureBoot` efivar byte = 0; `SetupMode` = 0), and `mokutil` is not installed. On this host the missing `mokutil` is harmless because SB is off; if SB were enabled, it would be a stop condition. `[M/I]`

### 7.4 Initramfs

If `AUTOLOAD=1` and the distro embeds NVIDIA modules in the initramfs, rebuild it before rebooting (`update-initramfs -u`, `dracut --force --regenerate-all`, `mkinitcpio -P`). The Arch packaging hook (`packaging/arch/51-nvdriver-firmware.conf`) includes only `gsp_tu10x.bin` / `gsp_ga10x.bin` from the retained store, not the pre-GSP packs under `/lib/firmware/nvidia-rs`. For a pre-GSP autoload-at-boot setup, verify that the pack is available before the root filesystem is up; if it is not, the module's `request_firmware` fails and the open continues without ACR (the code explicitly continues: `adapter_start.rs:2743-2767`). `[I/D/U: test an AUTOLOAD=1 pre-GSP boot in a VM]`

Measured: `/boot` is not readable by this user (`ls /boot` → permission denied), so the initramfs contents and naming on this host are unverified. `[M/U: inspect as root]`

### 7.5 Module parameters that matter here

| Parameter | Default | Meaning | Relevance |
|---|---|---|---|
| `pci_target` | `*` (installer) | bind one BDF or all | always set one BDF for trials |
| `runtime_engines` | `1` (installer) | persistent runtime after first open | required for CUDA |
| `driver_version` | `auto` | version reported/negotiated | set `580.196.11` here |
| `ga10x_gsp`, `ga10x_gsp_rm` | `1`, `580` | GSP-RM path/profile | irrelevant on Pascal |
| `gddr5x_timing_profile` | `0` | GP102/GP104 GDDR5X timing | opt-in; report says it conflicts with MCLK scripts on the branch |
| `pascal_cold_post_unverified` | `0` | allow cold POST beyond verified boards | cannot admit GP102 or GTX 1080 |
| `pascal_tlb_ack` | — | Pascal TLB ack | used in GP106M report |
| `unpriv_profiling` | `1` | non-root CUPTI/ncu/nsys | security-relevant |
| `unlock_nvenc_sessions` | `1` | remove 8-session NVENC cap | irrelevant to this engine |
| `enable_resizable_bar` | `1` | expand BAR1 | desktop/ReBAR side effects |
| `uvm_sysfs_compat` | `1` (per report) | present `/sys/module/nvidia_uvm` | needed for stock libcuda in a guest |
| `strict_version_check` | `0` | strict stock version matching | keep 0 or pin version |

Defaults from `docs/MODULE_PARAMETERS.md` and `gpu_owner.c`; installer defaults from `install.sh:134`. `[I]`

### 7.6 Exact rollback to the proprietary driver

`docs/INSTALL.md` "Rolling Back / Uninstalling" gives the canonical procedure:

```sh
sudo systemctl disable --now nvdriver-devnodes.service 2>/dev/null || true
sudo rm -f \
  /etc/modprobe.d/nvdriver.conf \
  /etc/modules-load.d/nvdriver.conf \
  /etc/udev/rules.d/70-nvdriver.rules \
  /etc/systemd/system/nvdriver-devnodes.service \
  /etc/systemd/system/nvidia-cdi-refresh.service.d/10-nvdriver-dev-char.conf \
  /usr/local/sbin/nvdriver-bind-dev-nodes \
  /usr/local/sbin/nvdriver-cdi-patch
sudo rm -rf "/lib/modules/$(uname -r)/updates/nvdriver"
sudo depmod -a
sudo systemctl daemon-reload
# rebuild the distro initramfs (update-initramfs -u / dracut --force --regenerate-all / mkinitcpio -P)
sudo reboot
```

`./uninstall.sh` automates the unload and file removal and unbinds `nvidia_rs` before `rmmod` (`uninstall.sh:193-236`); `REMOVE_FIRMWARE=1` also deletes `/lib/firmware/nvidia-rs`. On this host, add `mkinitcpio -P` for the initramfs and confirm that `/etc/modprobe.d/nvdriver.conf` did not blacklist stock (it does not under the default `AUTOLOAD=0`). `[I]`

A reboot is the reliable rollback because the stock driver only reinitializes cleanly from a cold boot after nvdriver has touched the GPU (`docs/INSTALL.md` Step 5: "If stock `nvidia.ko` previously initialized your GPU during the current boot, reboot once"). `[I]`

---

## 8. Security and trust model

### 8.1 Trust boundaries

nvdriver is a **root kernel module** that owns PCI device access, DMA mappings, the IOMMU view of the GPU, and the GPU's command processors. A bug can:

- corrupt host memory through DMA (the driver maps user and system pages for the GPU);
- hang the GPU or the host kernel (the project's own `AGENTS.md` §2 documents a PCI reset that left an open path in uninterruptible sleep and a reboot that hung systemd for 50 minutes);
- leave the card in a state where the stock driver cannot reinitialize it without a power cycle (`docs/GPU_BRINGUP_GUIDE.md:1-12`).

The project claims it never flashes VBIOS/InfoROM/fuses, so "no permanent bricking" in the flash sense; it does not claim the absence of host instability. `[I]`

### 8.2 Defaults that matter on a shared host

| Default | Effect | Source |
|---|---|---|
| `/dev/nvidia-rs-rmapi-ctl`, `-uvm`, `-modeset`, `-rmapi-gpuN` mode `0666` | any local user can open the GPU control, UVM and modeset nodes | `install.sh:597-600` |
| `renderD*` mode `0666`; `card*` mode `0660` | any local user can submit GPU work through DRM render nodes | `install.sh:602-603` |
| `unpriv_profiling=1` | non-root CUPTI/ncu/nsys hardware counters (`RMRestrictProfilingToAdminUsers=0`) | `gpu_owner.c:1207-1210` |
| `unlock_nvenc_sessions=1` | no 8-session NVENC cap; resource exhaustion is easier | `gpu_owner.c:764-767` |
| `dyn_bar1_p2p=1` | dynamic BAR1 P2P enabled by default on GSP-RM | `gpu_owner.c:1199-1202` |
| `disable_ecc=0` | ECC toggle opt-in; irrelevant on GeForce | `gpu_owner.c:1203-1206` |
| Firmware loaded from writable search paths | a writable higher-priority `firmware_class.path` can shadow the retained store | `docs/GSP_FIRMWARE.md`, "Runtime trust requirements" |

The stock driver also exposes 0666 device nodes, so this is not unique to nvdriver; the difference is that nvdriver adds **new** node names, a namespace launcher, a dev-node binder, and unprivileged profiling on by default, while its security review is a pre-1.0 project with a private reporting process (`SECURITY.md`). `[I/D]`

### 8.3 Why installing it on a shared CI host is dangerous

`build-host` is a shared, diskless Debian CI node with no GPU mentioned in `docs/ci.md`. Loading a kernel module there would still be host-wide and would:

- run a pre-1.0 module with DMA on a host other jobs depend on, for no GPU benefit;
- rewrite `/etc/modprobe.d`, `/etc/modules-load.d`, `/etc/udev/rules.d` and add a boot service, which on a diskless node may or may not persist but will affect the running system;
- make the `validate_all.sh` live step (`sudo insmod`, `/dev/nvidia-rsctl`) reachable in a CI context if someone runs the full gate; `CONTRIBUTING.md` says explicitly: "**Do not run `tools/validate_all.sh` on a shared or personal machine.**" `[I]`

The correct boundary is: build and offline tests on CI; any module load only on a disposable VM whose kernel is expendable. `[I/D]`

### 8.4 VFIO / disposable-VM guidance

The project's own recommended path is `tools/vm/run_vfio_guest.py --bdf <bdf> --driver rust`, which binds the GPU (and same-slot audio/USB functions) to `vfio-pci`, boots a guest with the staged module, and never rebinds automatically. The runner refuses a group containing an unrelated PCI device, takes a 90 s default timeout, and records bindings and tree/host input digests (`docs/GPU_BRINGUP_GUIDE.md` Step 2). For this host:

- `0000:01:00.0` + `01:00.1` are the same slot, so the runner's same-slot multi-function rule applies; check the IOMMU group first (`ls -la /sys/bus/pci/devices/0000:01:00.0/iommu_group/devices/`). `[U: run the read-only group check]`
- The guest needs the 580.196.11 userspace and NVRTC 12.9 visible. The runner exports the checkout read-only and stages stock modules; it fingerprints host `/usr` NVIDIA libraries and firmware, but `/opt/cuda` is not part of the documented export set. Plan to pass `LD_LIBRARY_PATH` or a guest NVRTC, and verify with `ldd`/`is_culib_present` before claiming a GPU failure. `[I/D]`

---

## 9. Feature unlocks versus the proprietary driver, and what an FP32 engine needs

nvdriver advertises a long unlock list (`docs/FEATURES.md`): P2P and Dynamic BAR1 on GeForce, unlimited NVENC sessions, zero-reboot ECC toggle, unprivileged profiling, full compute on mining cards, V100 HBM2 clock scaling, GDDR5X timing, PCIe Gen1–5/ASPM, SR-IOV/vGPU, and live clock offsets. `[I]`

Relevance to this engine:

| Unlock | What it changes | Matters for this FP32 fixture engine? |
|---|---|---|
| P2P / Dynamic BAR1 | peer memory access between GPUs | No — single device, no peer copies |
| Unlimited NVENC | concurrent encode sessions | No — no video |
| ECC toggle | ECC on/off without reboot | No — GeForce has no ECC; engine does not use it |
| Unprivileged profiling | non-root CUPTI/ncu/nsys | No — and it is a security negative |
| Mining-card compute | full compute on P102/P104/P106 | Only if such a card were used |
| HBM2/GDDR5X tuning | memory clocks/timings | Not for correctness; possible performance, but unproven on GP104 master |
| Clock offsets / V/F | core/memory clocks | Potentially, but GP104 report shows a **lower** fixed boost than stock |
| SR-IOV/vGPU | partitioning | No |
| Native display / Stage 2 | desktop output | No — and absent on Pascal |

The performance evidence that does exist is not a reason to switch:

- GTX 1080 FE, branch, `llama-bench` Qwen3.5 2B Q8_0: `pp512` 3455 ± 8 vs same-day stock 3256 ± 5 (nvdriver higher) and prior stock 3590 ± 8; `tg128` 84.50 ± 0.19 vs 85.41 ± 0.05 (slightly lower). The report itself notes nvdriver runs 1733 MHz vs stock 1860 MHz Boost 3.0 (`docs/FIELD-REPORT-gtx-1080-gp104.md:57-66`). `[I]`
- P106-090, branch, `sm_61` PTX FMA: 1.842 TFLOP/s vs stock 2.020 (−8.8%), D2D 79.240 vs 77.291 GB/s (+2.5%), memset parity, usable VRAM −436 MiB (`docs/p106-090-notes.md`). `[I]`
- No Pascal head-to-head exists for this engine's tiny kernels, which are launch-bound rather than bandwidth-bound. The Ada numbers (submit 1.66 µs vs 1.93 µs) do not transfer to Pascal. `[I/D]`

So the honest position: nvdriver's unlocks are mostly orthogonal to RUSTILIO, and its Pascal clock behavior may be a small regression rather than a gain. `[D]`

---

## 10. The CUDA-workload compatibility surface

### 10.1 What the kernel module owns

For the engine's path, the kernel must implement:

1. **Init and enumeration:** `cuInit`, `cuDeviceGetCount`, `cuDeviceGet`, `cuDeviceGetName`, `cuDeviceGetAttribute` (compute capability, memory-pools-supported), `cuDeviceTotalMem`.
2. **Primary context:** `cuDevicePrimaryCtxRetain` and release on drop, plus context binding.
3. **Memory:** `cuMemAlloc`/`cuMemAllocAsync` (chosen by the memory-pools attribute), `cuMemFree`/`cuMemFreeAsync`, `cuMemsetD8`/`cuMemsetD32`, `cuMemcpyHtoD`/`cuMemcpyDtoH`.
4. **Streams and events:** `cuStreamCreate` (`CU_STREAM_NON_BLOCKING`), `cuStreamSynchronize`, `cuEventCreate`, `cuEventRecord`, `cuStreamWaitEvent`, `cuEventSynchronize`, `cuEventDestroy`.
5. **Modules and launches:** `cuModuleLoadData` with PTX (JIT happens in userspace; the kernel maps and tracks the resulting code), `cuModuleGetFunction`, `cuLaunchKernel` (a 128-thread block, grid `ceil(rows/128)`), and the implicit stream ordering.
6. **Error reporting:** `cuGetErrorString`/`cuGetErrorName` are userspace, but the kernel's status codes feed them.

These are exactly the RM control, UVM and channel objects that nvdriver's 2,107-method table and 73 UVM routes cover in principle. `[I/D]`

Evidence for the API list: `cudarc` `CudaContext::new` calls `result::init()` → `cuInit(0)` (`.../cudarc-0.19.10/src/driver/result.rs:89`), `device::get`, `primary_ctx::retain` → `cuDevicePrimaryCtxRetain` (`result.rs:459`), and `cuDeviceGetAttribute` (`result.rs:150`); `load_module` → `cuModuleLoadData` (`result.rs:1167`); `cuLaunchKernel` (`result.rs:1333`); `alloc` chooses `cuMemAllocAsync` or `malloc_sync` (`src/driver/safe/core.rs:1623-1632`); `alloc_zeros` calls `memset_zeros` (`core.rs:1652-1658`); event tracking creates two events per allocation (`core.rs:1633-1640`). `[I]`

### 10.2 What stock userspace owns

- **NVRTC** compiles `cuda/matvec.cu` at runtime for `compute_{major}{minor}` (`src/cuda.rs:28-42`); on this host that is `compute_61`.
- **PTX JIT** in `libnvidia-ptxjitcompiler.so.580.196.11` turns PTX into SASS. nvdriver never sees PTX; it sees the module-load and code-mapping requests that follow.
- **libcuda** owns the ioctl protocol, version negotiation, the CUDA runtime API, error strings, and the decision to call UVM or RM.
- **NVML / `nvidia-smi`** own the query surface; they depend on kernel procfs/sysfs/ioctls but parse and format in userspace.

Consequence: a PTX/NVRTC problem is a **userspace** failure and will reproduce on stock; a context/allocation/launch failure is a **kernel** failure and is nvdriver's responsibility. The engine's error strings already separate these (`CUDA NVRTC is not loadable`, `CUDA initialization`, `CUDA PTX loading`, `CUDA matvec launch`). `[I/D]`

### 10.3 The engine's actual call sequence

`Cuda::new(device)`:

1. `is_culib_present()` (dlopen `libcuda.so.1`; no device work).
2. `CudaContext::new(device)` → `cuInit`, `cuDeviceGet`, `cuDevicePrimaryCtxRetain`, `cuDeviceGetAttribute(MEMORY_POOLS_SUPPORTED)`, bind to thread.
3. `ctx.name()` → `cuDeviceGetName`; `ctx.compute_capability()` → two attribute reads.
4. NVRTC `compile_ptx_with_opts` for `compute_61`.
5. `ctx.load_module(ptx)` → `cuModuleLoadData` (JIT).
6. `module.load_function("matvec_f32"/"relu_f32"/"add_input_f32")` → `cuModuleGetFunction`.
7. `ctx.new_stream()` → `cuStreamCreate` with non-blocking flag.

Each `evaluate` then does `cuMemAlloc` + `cuMemsetD8` for the output, `cuMemcpyHtoD` for the input, `cuLaunchKernel`, `cuMemcpyDtoH`, `cuStreamSynchronize`; each `CudaSlice` also records events. `[I]`

This is a small but non-trivial surface: it includes primary context (the documented Pascal failure point), memset, events and PTX module load. It does **not** include UVM managed memory, graphs, cuBLAS, cuFFT, IPC, or multi-context. A pass on `check-cuda` would therefore be a real but narrow result. `[D]`

---

## 11. Observable differences and failure signatures

| Symptom | Likely cause | Evidence |
|---|---|---|
| `Failed to initialize NVML: GPU access blocked by the operating system` | stock libcuda checks `/sys/module/nvidia/initstate == live`; nvdriver does not own the name or the process is not in the namespace | `docs/INSTALL.md` Troubleshooting; `README.md` Volta section |
| `cuInit` returns 999 in a VFIO guest | stock libcuda probed `/sys/module/nvidia_uvm/initstate`, failed, tried `nvidia-modprobe -u`, and aborted | `docs/INSTALL.md` "cuInit returns 999" |
| `cuDevicePrimaryCtxRetain` returns 999 | GPU runtime came up without a usable compute context; on GP106M accompanied by `RM_CONTROL cmd=0xa06c0101 status=0x65` and SEC2 `MAILBOX0=0x29` | `docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md` |
| `RM_CONTROL 0x2080xxxx status 0x56` | class/method not implemented for that object, or command sent to a class that does not own it | `docs/GPU_BRINGUP_GUIDE.md` decoding section |
| `nvidia_rs: /proc/driver/nvidia already exists; skipping procfs tree` | stock `nvidia`/`nvidia_uvm` still registered procfs; handoff incomplete | `docs/GPU_BRINGUP_GUIDE.md` Stage 3b note |
| `nvidia-smi` shows placeholder clocks/power on GTX 1080 | NVML telemetry unwired for `0x1b80`; INA3221 gated behind Boost3 scope | `docs/FIELD-REPORT-gtx-1080-gp104.md:76` |
| `hwmon` `power1_average`, `pstate`, `temp*_max/crit` return `-ENODATA` | same telemetry gap | same report |
| Usable VRAM 427–436 MiB lower than stock | `legacy_vram_window()` reserve differs from stock | GP104/P106 reports |
| `Devinit DMA retained` | Pascal Devinit DMA could not be drained; module pins itself | `docs/MODULE_PARAMETERS.md:30`; `docs/INSTALL.md` GP104 recovery |
| `GSP-RM not confirmed stopped` / `quarantined DMA context retaining N allocations` | teardown could not prove firmware stopped; FLR via `release_retained` is the only recovery | `docs/INSTALL.md` |
| `Module nvidia_rs is in use` after workloads | a process still holds a node, or the runtime worker is parked | `docs/INSTALL.md`; Stage 3b |
| `insmod: Unknown parameter` | branch-only parameter used on master (e.g. `gp104_runtime_boost`; `gp10x_mclk_p0` has no parameter definition on master) | measured absence in this checkout |
| After `rmmod`, any `/dev/nvidia*` open re-modprobes `nvidia_rs` with default options; next `insmod` fails `File exists` | udev rule + module alias behavior; the GTX 1650 report hit this twice | `docs/FIELD-REPORT-gtx1650-tu117-vfio.md:204` |
| `nvidia-smi` reports the installed userspace version while GSP-RM runs a different release | version auto-negotiation deliberately adopts the userspace version | `docs/FIELD-REPORT-cmp-50hx-tu102.md:67` |
| `cuInit` 803 on mixed 580/620 userspace | shared fallback version tracks the most recent negotiation | `docs/MODULE_PARAMETERS.md:44-46` |

`[I]`

---

## 12. Evidence inventory

| Family / board | Silicon-verified | Offline-verified only | Branch-only in this checkout | No evidence |
|---|---|---|---|---|
| Volta V100 | 8× V100-SXM2 0-diff; Quadro GV100 live | — | Titan V | Titan V CUDA |
| Volta CMP 100-210 | 100-210 live | — | — | — |
| Turing TU106/TU117/TU102 | RTX 2060, GTX 1650, CMP 50HX, Quadro RTX 6000 | TU104 bring-up | RTX 2070 compute/display | T4 |
| Ampere GA102/GA104/GA100 | A4500, 3090, 3080 Ti, 3050M, A100 VFIO | A16/A10/A10G/A2 | 3070 LHR smoke | — |
| Ada AD107/AD102 | 4060 full stack; 4090 community | L4/L40/L20 | 4090 615 profile | — |
| Blackwell 2 | 2× 5060 Ti; RTX PRO 6000 | RTX PRO workstation | 5070/5070 Ti | — |
| Hopper / Blackwell 1 / Rubin | none | 119/119 mock + 19/19 oracle claims | — | all silicon |
| **Pascal GP104 GTX 1080** | **branch `aaeb3499` only, warm handoff** | MMU/ACR/clock tables | **yes** | **master, 580.196.11, engine-shaped** |
| **Pascal GP102 GTX 1080 Ti** | **PR branches (#545 etc.), not in checkout** | same | **yes** | **master, 580.196.11, this checkout** |
| Pascal GP106 | P106-090 branch; GTX 1650 is Turing, not Pascal | same | GTX 1060M / P106 V3 | master CUDA context |
| Pascal GP100 | 2×/4× P100 live (llama.cpp) | same | — | CUDA compute (explicitly no FECS/GPCCS) |
| Pascal GP107 | P2000 Mobile, GTX 1050 Ti | same | — | — |
| Maxwell GM107 | GTX 750 Ti branch; Tesla M10 branch | same | yes | master CUDA |
| Kepler GK10x | recognition/VRAM sizing only | yes | — | compute (fail-closed) |

The "offline-verified" claim rests on the project's own numbers (`119/119 mock_gv100_diff.py`, `19/19 oracle_gsp_620.py`, "1,717+ passing Rust unit/oracle tests", `docs/GPU_SUPPORT_MATRIX.md:78`). I did not run the suites; they are `[I]` from documentation, `[U]` as executed evidence. `[I/U]`

The most important inventory fact for this decision: **the checkout proves code, not Pascal CUDA execution.** The only Pascal CUDA runs in the tree are reports whose enabling commits and parameters are absent from `1980a84`, and the one `master` reference in the matrix is a failure (GTX 1060 3GB, 999). `[I/D]`

---

## 13. Risk register

Likelihood/impact are for a trial on this workstation, not for a datacenter fleet.

| ID | Risk | Likelihood | Impact | Mitigation | Owner |
|---|---|---|---|---|---|
| R1 | Host hang or oops during first open; reboot hangs and needs a power cycle | Medium | High | VFIO only; serial console; no bare-metal first run; keep a second machine | Platform owner |
| R2 | Desktop loss when stock modules are unloaded | High | Medium | Never install on the workstation desktop; use a VM; or boot a separate kernel entry | Platform owner |
| R3 | GPU left uninitialized for stock after a failed bring-up | Medium | High | Cold boot after any failure; never sysfs-reset; follow `AGENTS.md` stop rules | Platform owner |
| R4 | `cuDevicePrimaryCtxRetain` fails on GP102/GP104 on master | Medium-High | Medium | Accept as a possible result; capture the exact RM status; do not patch symptoms | Engine lead |
| R5 | Pre-GSP firmware missing (no 580.178.04 object) | High | Medium | Fetch and SHA-verify 580.178.04 object before the trial; stage `/lib/firmware/nvidia-rs` | Platform owner |
| R6 | Bridge build fails (`CONFIG_MODVERSIONS` off) | Certain | Low | `BUILD_BRIDGES=0`; use built-in UVM and standalone modules | Build owner |
| R7 | Version drift between 580.196.11 userspace and 580.178.04 kernel semantics | Medium | Medium | Pin `driver_version=580.196.11`; capture every `0x56`; compare stock transcripts | Engine lead |
| R8 | Security exposure if installed on a shared host (0666 nodes, unpriv profiling) | High if shared | High | Never install on CI; single-owner VM; set `unpriv_profiling=0` if it ever runs multi-user | Security reviewer |
| R9 | Misleading benchmark: llama.cpp parity is not this engine's launch-bound workload | High | Medium | Gate correctness first; benchmark only after `check-cuda` passes; record clocks | Engine lead |
| R10 | Upstream churn: branch-only Pascal stack not merged; APIs/params change | High | Medium | Pin a commit; record `modinfo` and `srcversion`; re-verify before every claim | Research lead |
| R11 | Licence/provenance review needed for vendored MIT MMU/ucode | Low | Medium | Keep `abi/mmu/provenance.json` and `licenses/` with any redistribution; legal review | Research lead |
| R12 | Rollback incomplete (initramfs or udev leftovers) | Medium | Medium | Use `uninstall.sh` + rebuild initramfs + reboot; verify `lsmod`, `modinfo`, nodes | Platform owner |
| R13 | VFIO group contains an unrelated device | Low | Low | Read the IOMMU group first; do not force-bind | Platform owner |
| R14 | Firmware/ucode trust: writable firmware path shadows retained store | Low | High | Root-owned search path; no world-writable overrides | Security reviewer |

---

## 14. Owner decisions required

1. **Is nvdriver in scope at all?** Options: (a) research-only, no product dependency; (b) an experimental optional backend; (c) a supported platform. Recommendation: (a) until a master-based Pascal CUDA result exists.
2. **Which card is the trial target?** Recommendation: `0000:01:00.0` (GP102 1080 Ti) first, because it is the faster card and has the older but broader PR history; fall back to `0000:03:00.0` (GP104 1080) only after a clean GP102 result. Both are display controllers, so both require a VM or a desktop outage.
3. **Which nvdriver revision?** Options: `master 1980a84` (reproducible here) or a branch carrying the GP104 signed-PMU/Boost3/MCLK stack (not in this checkout). Recommendation: `1980a84` first; do not chase branch-only parameters until master is measured.
4. **Which userspace version to pin?** Recommendation: `driver_version=580.196.11`, matching the host, with `strict_version_check=0`; record every `0x56` and compare against stock.
5. **What is the acceptance gate?** Recommendation: the engine's `cargo run --features cuda -- check-cuda 0` must print `CUDA parity PASS` and exit 0, on the same guest where stock first passed the same gate. No benchmark claim before that.
6. **Security posture.** Recommendation: no install on `build-host`; no `AUTOLOAD=1` anywhere; VFIO only; `unpriv_profiling=0` if the host is ever multi-user.
7. **Firmware acquisition.** Approve a one-time fetch of the 580.178.04 `nv-kernel.o_binary` (network) or an extracted `.run`, with SHA-256 verification, and stage it outside the repo.
8. **Documentation/claim policy.** Recommendation: do not state "nvdriver supports Pascal" in project docs; state "nvdriver was evaluated in a VFIO VM on GP102/GP104 with these results" once measured.
9. **Who owns the rollback drill?** A named platform owner must rehearse `uninstall.sh` + initramfs rebuild + reboot on the trial host before the first module load.

---

## 15. Falsifiable next experiment

**Hypothesis H1:** On a disposable VFIO guest on `0000:01:00.0` (GP102 GTX 1080 Ti), nvdriver `1980a84` built for `7.3.9-1-cachyos`, loaded with `runtime_engines=1 pci_target=0000:01:00.0 driver_version=580.196.11`, after a stock 580.196.11 warm handoff, runs RUSTILIO's `check-cuda 0` to `CUDA parity PASS` with exit 0.

This is falsified by any of: `cuInit`/`cuDevicePrimaryCtxRetain` returning 999; an RM control status other than 0 on the context/alloc/module paths; a launch or sync error; a data mismatch outside `1e-5 + 1e-5·|cpu|`; or a hang/timeout. Any of those is a real result, not a reason to patch.

### Preconditions (all read-only or offline)

1. Confirm the IOMMU group of `0000:01:00.0` and that only same-slot functions share it.
2. Confirm stock `nvidia`/`nvidia-uvm` versions and that no process holds `/dev/nvidia*`.
3. Build `1980a84` in a scratch clone: `make modules` (expect `LLVM=1` auto), then `python3 tools/check_kernel_module.py`; record the module sha256 and `modinfo` version/srcversion.
4. Acquire the 580.178.04 `nv-kernel.o_binary`, verify its SHA-256, extract `gp10x.fw` with `tools/extract_gv100_firmware.py --family gp10x`, and stage it under the guest's `/lib/firmware/nvidia-rs/580.178.04/`.
5. Confirm the guest can load NVRTC 12.9 and `libcuda.so.580.196.11` (the engine's `is_culib_present` and NVRTC path). If `/opt/cuda` is not exported by the runner, set `LD_LIBRARY_PATH` in the guest command.

### Procedure

1. In the guest, run the engine's gate on **stock first**: `cargo run --locked --release --features cuda -- check-cuda 0`; require `CUDA parity PASS`. This proves the guest, the engine and Pascal sm_61 are sound before nvdriver is involved.
2. Unload stock (or let the runner stage it), load `nvidia_rs.ko` with the parameters above, and confirm `/proc/driver/nvidia/gpus/0000:01:00.0/information` and the hwmon node appear.
3. Run the same `check-cuda 0` under nvdriver.
4. Capture: full `dmesg` from before `insmod`, the exact RM/UVM statuses on failure, `nvidia-smi -q`, hwmon, `modinfo`, `srcversion`, the engine's stdout/stderr, and the guest's exit status.
5. Unbind and `rmmod`; verify no Xid/DMAR/oops; restore stock in a fresh boot.

### Pass / fail and time box

- **Pass:** `CUDA parity PASS`, exit 0, all deltas printed, no fault, clean unload, and a second run reproduces it.
- **Fail:** any documented signature in §11; record it as the boundary.
- **Time box:** one working day for the GP102 arm; stop at the first hang and power-cycle the VM, not the host.

### Secondary arms (only after H1 passes)

- Repeat on `0000:03:00.0` (GP104 1080) to test the die the field report used.
- Run the same gate against a branch carrying the GP104 signed-PMU/Boost3/MCLK stack; if the branch is used, record its commit and the exact parameter set, because it is not reproducible from `1980a84`.
- Compare clocks and usable VRAM against stock in the same guest; report them even if correctness passes.

### What would change the recommendation

A clean H1 pass on master would justify a second, larger experiment: a small model path on CUDA in the same VM, then a measured comparison against stock on the same guest. A clean H1 failure would close the alternate-driver track for Pascal on this host until upstream publishes a master-based GP102/GP104 CUDA result.

---

## 16. Reference table

| Path or URL | What it establishes |
|---|---|
| `/tmp/nvdriver-src/README.md` | project claim, family table, build/install overview, bridges, limitations |
| `/tmp/nvdriver-src/AGENTS.md` | REA-first rules, machine-safety incidents, validation gate, no-reset rules |
| `/tmp/nvdriver-src/docs/GPU_SUPPORT_MATRIX.md` | per-product dial values and Pascal rows (lines 40–44), `2,107/2,107` claim (line 78) |
| `/tmp/nvdriver-src/docs/PARITY_AND_UNLOCKS.md` | 43-chip table, Pascal "partial hardware coverage", verified workloads, `2,096/2,096` claim |
| `/tmp/nvdriver-src/docs/INSTALL.md` | per-distro prerequisites, Secure Boot/MOK, firmware, initramfs, rollback, failure troubleshooting |
| `/tmp/nvdriver-src/docs/FEATURES.md` | full unlock list and goals |
| `/tmp/nvdriver-src/docs/PERFORMANCE.md` | measured head-to-head tables (V100, RTX 4060, cross-arch) |
| `/tmp/nvdriver-src/docs/MODULE_PARAMETERS.md` | module options and defaults, including `pascal_cold_post_unverified` (line 30) |
| `/tmp/nvdriver-src/docs/DRIVER_PROFILES.md` | 615/620 GMCAPI profiles, selection, generation |
| `/tmp/nvdriver-src/docs/GPU_BRINGUP_GUIDE.md` | safety rules, VFIO runner, `bringup=0..9`, log decoding |
| `/tmp/nvdriver-src/docs/AUTO_TUNE.md` | `nvdriver-tune` calibration and fault ratchet |
| `/tmp/nvdriver-src/docs/FIELD-REPORT-gtx-1080-gp104.md` | GP104 branch CUDA result, 580.196.11, telemetry and clock gaps, rollback |
| `/tmp/nvdriver-src/docs/FIELD-REPORT-gtx-1060-mobile-gp106m.md` | master GP106M failure at `cuDevicePrimaryCtxRetain` 999 |
| `/tmp/nvdriver-src/docs/FIELD-REPORT-gm107-750ti-big-pages.md` | GM107 A/B big pages, llama.cpp 15% tg gain |
| `/tmp/nvdriver-src/docs/FIELD-REPORT-gm107-750ti-stride-sweep.md` | 139-point sparse-read sweep, correction to the big-page report |
| `/tmp/nvdriver-src/docs/p106-090-notes.md` | GP106 V3 branch, 580.196.11, CachyOS 7.3.9, sm_61 FMA and VRAM numbers |
| `/tmp/nvdriver-src/docs/GSP_FIRMWARE.md` | GSP image layout, lookup order, trust requirements |
| `/tmp/nvdriver-src/docs/KERNEL_COMPAT.md` | 5.15–7.4 guards, IBT/rethunk, 7.3 changes |
| `/tmp/nvdriver-src/docs/RUNTIME_KTHREAD_STATES.md` | parked `nvidia_rs_rtN` semantics |
| `/tmp/nvdriver-src/docs/OFFLINE_TESTING.md` | offline replay and fuzz coverage |
| `/tmp/nvdriver-src/dkms.conf` | 0.4.0 package, four modules |
| `/tmp/nvdriver-src/version.mk` | 0.1.0 project, 580.178.04 reference |
| `/tmp/nvdriver-src/rust-toolchain.toml` | 1.100.0, `x86_64-unknown-none` |
| `/tmp/nvdriver-src/Makefile`, `utils.mk` | build targets, LLVM auto-detect, kernel Rust flags |
| `/tmp/nvdriver-src/install.sh` | installer behavior, `AUTOLOAD`, blacklist, udev 0666, signing |
| `/tmp/nvdriver-src/uninstall.sh` | unload/unbind and file removal |
| `/tmp/nvdriver-src/kernel-open/Kbuild`, `kernel-open/nvidia/pci_driver.c` | module composition, no `MODULE_DEVICE_TABLE` (line 1294) |
| `/tmp/nvdriver-src/kernel-open/nvidia/gpu_owner.c` | defaults for NVENC, P2P, ECC, profiling (lines 764–767, 1199–1210) |
| `/tmp/nvdriver-src/kernel-open/uvm_bridge/uvm_bridge.c` | UVM bridge symbols and forwarding |
| `/tmp/nvdriver-src/src/nvidia/src/rmapi/control_table.rs:34` | 2,107 RM methods |
| `/tmp/nvdriver-src/src/nvidia/src/uvm/ioctl.rs:158,302` | 45 + 28 UVM routes |
| `/tmp/nvdriver-src/src/nvidia/src/gpu/legacy_hal.rs:190-216` | GP100 no-compute log, chip capability model |
| `/tmp/nvdriver-src/src/nvidia/src/gpu/vbios_devinit.rs:57,65-72` | GTX 1080 / GP102 cold-POST refusal |
| `/tmp/nvdriver-src/src/nvidia/kernel/devinit_bringup.rs:1909-1998` | `gp104_runtime_vram` admission |
| `/tmp/nvdriver-src/src/nvidia/kernel/adapter_start.rs` | pre-GSP sequence, Pascal runtime activation, GDDR5X timings |
| `/tmp/nvdriver-src/abi/mmu/pascal_mmu.c:26-32` | Pascal 5-level V2 page-table mapping |
| `/tmp/nvdriver-src/abi/mmu/provenance.json` | NVIDIA MIT UVM MMU source provenance |
| `/mnt/data/git/rustilio-engine/README.md` | engine's CUDA path, NVRTC + driver API, acceptance command |
| `/mnt/data/git/rustilio-engine/docs/architecture.md` | engine boundary, fixtures, CUDA workspace model |
| `/mnt/data/git/rustilio-engine/docs/ci.md` | build-host lane, runner image, no GPU gate |
| `/mnt/data/git/rustilio-engine/docs/parity/strata-v0.2.38.md` | DEV-01 "Hardware open" status for NVIDIA CUDA |
| `/mnt/data/git/rustilio-engine/src/cuda.rs` | exact engine CUDA calls |
| `/mnt/data/git/rustilio-engine/src/main.rs:87-140` | `check-cuda` acceptance details |
| `/home/build-host/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/cudarc-0.19.10` | driver API call sites (`result.rs:89,150,459,1167,1333`; `safe/core.rs:1623-1658`) |
