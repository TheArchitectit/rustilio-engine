# G1 current-upstream compatibility review

**Review identity:** `107c1110a4d2defad8a6c8e91f38e81ead25d367` -- review identity, not a pin, not a version. The review is authored at the live upstream tip observed at task start, under the no-pin contract in [`docs/GPU-PLAN.md`](../GPU-PLAN.md) ("Live upstream, no pin"). The identity is a label for this reading only; it freezes nothing and asserts no upstream release.

The refresh-then-validate command printed exactly:

```text
PASS nvdriver master 107c1110a4d2defad8a6c8e91f38e81ead25d367 advanced from a03e4123f42357c3dded2f2abe719704ac4284ce
```

`python3 -B scripts/check-nvdriver.py --verify-only --expect a03e4123f42357c3dded2f2abe719704ac4284ce` then FAILed on drift, exactly as the identity rule anticipates:

```text
FAIL: live upstream tip 107c1110a4d2defad8a6c8e91f38e81ead25d367 is not expected a03e4123f42357c3dded2f2abe719704ac4284ce
```

The refresh had advanced the tip one commit past the re-baselined identity, so this review adopts the new tip rather than stopping. Confirmation:

```text
PASS nvdriver master 107c1110a4d2defad8a6c8e91f38e81ead25d367 matches expected 107c1110a4d2defad8a6c8e91f38e81ead25d367
```

Both PASS lines and the intervening FAIL line are measured (commands above, run from the repository work tree). The new commit is `107c1110 gp100_cold_post: start a P100 again after a system sleep took its power (#2943)`; it is a Pascal-only cold-POST change and is carried into the review below. The checkout was strictly behind the live tip and fast-forwarded; it was never ahead, so no force or reset was considered.

## Scope and method

- This is a static paper review of the dedicated local nvdriver checkout at the review identity. It covers (a) kernel/module parameters as current upstream exposes them, (b) historical cold-POST behavior reported as history, (c) what current upstream does and does not cover, and (d) the explicit non-claim about the 16 GiB Ada product GPU.
- Method: read-only inspection only -- `Read`, `Grep`, `ls`, and read-only `git log` / `git show` in the nvdriver tree. Nothing in that tree was executed: no script, test, build, cargo, make or install. This review is not a device run and not a transfer. It is review-only, with no transfer claim.
- The repository-side commands are limited to the two `scripts/check-nvdriver.py` invocations recorded above. No driver was installed or loaded, no GPU was opened, and no hardware was touched.
- Upstream facts are cited to a path or `file:line` at the review identity; where an older revision is cited it says so and is historical only.

## Kernel and module parameters

All rows below are inspected at the review identity: the declaration and default are read from the cited source, and the human-readable inventory is `docs/MODULE_PARAMETERS.md`. Parameter names and defaults are upstream facts; the review makes no claim that any of them is set on our cell.

Module options declared in the `nvidia_rs` shim (`kernel-open/nvidia/`):

| Parameter | Default / mode | Declared at | What it selects |
| --- | --- | --- | --- |
| `pci_target` | `*` (comma list, or empty) | `kernel-open/nvidia/pci_driver.c:80` | BDF list for ownership/bring-up; empty acquires no GPUs |
| `runtime_engines` | `1` | `kernel-open/nvidia/gpu_owner.c:215` | First-open stages through level 9 plus live engines across sessions |
| `hardware_inventory` | bool | `kernel-open/nvidia/gpu_owner.c:79` | Read-only hardware inventory path |
| `bringup` / `bringup_bar1` | staged | `kernel-open/nvidia/gpu_owner.c` (bring-up level and BAR1 flag) | Bring-up depth |
| `pascal_cold_post_unverified` | `0` (opt-in, `0400`) | `kernel-open/nvidia/gpu_owner.c:219` | Pascal PMU cold POST on unverified GP102/GP104/GP106/GP107/GP108 boards |
| `gp100_cold_post` | `0` (opt-in, `0400`) | `kernel-open/nvidia/gpu_owner.c:223` | Start a never-initialized Tesla P100 PCIe 16 GB (`10de:15f8`) from its own VBIOS |
| `gp100_cold_fb` | `7` | `kernel-open/nvidia/gpu_owner.c` (below `gp100_cold_post`) | Memory-controller words written only on a P100 that `gp100_cold_post` started |
| `gsp_abi` | `620` (`580` compat) | `kernel-open/nvidia/rmapi_node.c:1418` | GSP-RM wire ABI for Turing through Rubin |
| `ga10x_gsp` / `ga10x_gsp_rm` | `1` / release string | `kernel-open/nvidia/ga10x_adapter.c:39` and `:68` | Turing-through-Blackwell GSP-RM boot path and release |
| `driver_version` / `strict_version_check` | `auto` / `0` | `kernel-open/nvidia/rmapi_node.c:1425`, `:1428` (redeclared at `:1434`, `:1437`) | Per-open version negotiation and its fallback policy |
| `enable_resizable_bar` | `1` | `kernel-open/nvidia/pci_adapter.c:100` | Automatic BAR1 expansion |
| `force_p2p` | `0x11` | `kernel-open/nvidia/rmapi_node.c:1407` | PCIe P2P read/write; `0x211` adds atomics |
| `dyn_bar1_p2p` | `1` | `kernel-open/nvidia/gpu_owner.c:1250` | Dynamic BAR1 P2P through GSP-RM registry keys |
| `system_memory_pool_retain_mb` | `0` | `kernel-open/nvidia/rmapi_node.c:1333` | System-memory page-pool trim on client close |
| `uvm_pma_window` | `0` (fail-closed) | `kernel-open/nvidia/gpu_owner.c:235` | UVM bridge PMA window on GV100 and pre-GSP GPUs |

Registry-key style names appear in two forms, both inspected:

- Stock-compatible `NVreg_*` names are documented in `docs/MODULE_PARAMETERS.md`: `NVreg_GrdmaPciTopoCheckOverride` (`:30`), plus `NVreg_SystemMemoryPoolRetainMB` and `NVreg_ForceP2P` recorded as the `NVreg_` alias of the module options above in the upstream running log (`HANDOFF.md:489` and `:490`).
- GSP-RM registry defaults are generated per release (`src/nvidia/src/profile.rs`, for example the `NVreg_ImexChannelCount` comment at `:342`), and several module options translate to registry keys: `dyn_bar1_p2p` sets `RMDynBar1P2PEnable=1`, `RMDisableFeatureDisablement=1` and `RMForceP2PType=2`; `unpriv_profiling` sets `RMRestrictProfilingToAdminUsers=0` (`docs/MODULE_PARAMETERS.md:36`-`:37`).

The full option inventory, including the GV100 HBM2 and P0 clock dividers, `gddr5x_timing_profile`, `pcie` generation overrides, idle P-state governor, telemetry cache TTL and the suspend/sleep options, is `docs/MODULE_PARAMETERS.md`. None of it is exercised here.

## Historical cold-POST behavior

This section is history, not a current claim.

- At snapshot `4df468f70b5034b6bde81078aa619768e1904b9b`, `cold_post_admitted` in `src/nvidia/src/gpu/vbios_devinit.rs` returned `false` for any GTX 1080 device ID and for any `PascalDevinitChip::Gp102`, and otherwise fell through to verified-device or opt-in admission (inspected: `git show 4df468f70b5034b6bde81078aa619768e1904b9b:src/nvidia/src/gpu/vbios_devinit.rs`, function at that snapshot's line 60). That is one function at one revision, not a blanket unsupported verdict on either die.
- The public field report `docs/FIELD-REPORT-gtx-1080-gp104.md` records a single GTX 1080 FE run on a contributor branch at base commit `aaeb3499` (branch `feat/gp104-gtx1080-gddr5x-qualification`), warm handoff after a stock driver prepared the card, and states its own branch provenance. Reading that report is inspected. The report's own performance and parity claims are historical third-party observations at that branch, not current evidence at this review identity, and the report itself is not about cold POST on a card the firmware never initialized.

What is current at the review identity is stated separately and only as an inspected change: the function no longer short-circuits `Gp102` (`src/nvidia/src/gpu/vbios_devinit.rs:93`-`:106` at the review identity). A verified device runs by default only when the live `PMC_BOOT_0` chip matches its entry (`:101`-`:105`); every other board needs `pascal_cold_post_unverified` (`:104`). Commit `9ccf121c gp102: wire ChipId::Gp102 into Pascal PMU cold-POST admission (#2926)` is the change that wired GP102 into that admission (inspected: commit subject and the caller at `src/nvidia/kernel/devinit_bringup.rs:2003`). This still qualifies only Pascal GP102-GP108 and the separate GP100 (`10de:15f8`) path; it says nothing about Ada.

## Current upstream coverage

Row-style summary. Each row is inspected at the review identity unless it restates a matrix dial, whose own terms are the upstream project's.

| Surface | Covered by current upstream | Not covered |
| --- | --- | --- |
| Pascal cold POST (GP102-GP108) | PMU Devinit path with verified defaults and opt-in for unverified boards (`vbios_devinit.rs:93`, `devinit_bringup.rs:2003`) | No Ada equivalent; no verification promise beyond the named Pascal boards |
| Pascal cold POST (GP100) | A separate VBIOS DEVINIT start for `10de:15f8` only (`gp100_cold_post`, `gpu_owner.c:223`; `gp100_cold_post.rs`) | No other device; one attempt per card per load plus one sleep retry (`107c1110`) |
| GSP-RM boot | Turing through Blackwell/Rubin via `ga10x_gsp`, `gsp_abi` and signed firmware lookup (`docs/GSP_FIRMWARE.md`) | Userspace supplied separately; firmware must be present and signed |
| Ada silicon (matrix) | Ada rows in `docs/GPU_SUPPORT_MATRIX.md` are the project's own dial values; the Ada GeForce row is 75 percent partial silicon on named boards, and the matrix states results apply to the named devices and workloads | No verified result names a 16 GiB AD103 part; other Ada parts are not covered by the named results |
| Module parameters and tuning | The options above and the full `docs/MODULE_PARAMETERS.md` inventory | Per-BDF tuning only where a map option exists; no option qualifies a cell |
| Kernel-version support | `docs/KERNEL_COMPAT.md` and the shim guards it documents | No claim about our kernel or our guest |

Two limits on reading the matrix are upstream's own: the dial values are the project's status markers, and "Silicon results apply to the named devices and workloads" (`docs/GPU_SUPPORT_MATRIX.md:5`). A row is not a transferable verdict for an unnamed sibling part.

## Ada non-claim

Neither the upstream coverage matrix nor the historical cold-POST function qualifies the 16 GiB Ada product GPU.

- The historical function is Pascal-only, and the current cold-POST code paths are Pascal-only. Ada parts boot through GSP-RM from signed firmware and require a firmware-initialized card; no cold-POST path for Ada exists in the tree at the review identity (inspected at the review identity: `git grep cold_post_admitted` returns two production call sites, the Pascal cold-POST admission path at `src/nvidia/kernel/devinit_bringup.rs:2003` and a log-text-only use inside `no_vram_size_log` at `src/nvidia/src/mmu/vram.rs:748-749`; the latter is reached only when `PascalDevinitChip::from_chip_id` returns `Some`, so it selects error text and opens no Ada cold-POST path).
- The matrix's Ada rows name other boards. The GeForce RTX 40 Series Ada row lists dies AD102-AD107 and models 4090-4050, but the individually verified devices are only 4090, 4060 and 4060 Laptop; no verified result names a 16 GiB AD103 part. The matrix says results apply to the named devices and workloads, and a row is not a transferable verdict for an unnamed sibling part. A matrix cell therefore does not qualify the 16 GiB Ada product GPU.
- A Pascal result is not transferable to the Ada target. Under D-REV-3 the Pascal cell and the Ada cell are separate gates; a result observed in one is never credited to the other, and every claim names its cell.

For this review the Ada target remains unqualified: no same-cell run, no matrix row, and no historical function is a qualification.

## Drift since the previous review label `526f1d916d6c9eb6f981f4cbe8e168ec9f361e10`

Full chain, all distances computed with read-only `git rev-list --count`:

| Anchor | Role | Distance to next |
| --- | --- | --- |
| `4df468f70b5034b6bde81078aa619768e1904b9b` | historical citations snapshot only | 9 commits to `526f1d9` |
| `526f1d916d6c9eb6f981f4cbe8e168ec9f361e10` | previous review label (historical) | 123 commits to `e7edb319` |
| `e7edb3195ac005f44141638325e726735cdc3973` | intermediate run-start, superseded by drift (historical) | 2 commits to the review identity |
| `a03e4123f42357c3dded2f2abe719704ac4284ce` | re-baselined identity this task expected; superseded by one further commit at task start (historical) | 1 commit to the review identity |
| `107c1110a4d2defad8a6c8e91f38e81ead25d367` | this review identity (label, not a pin) | -- |

`526f1d9..107c1110` is 125 commits. Each subject below is inspected (`git log --oneline`); a trailing `[surface]` marks a commit that touched a kernel, GSP or module-parameter surface (`kernel-open/`, `src/nvidia/kernel/`, `src/nvidia/src/gpu/gsp*`, `docs/MODULE_PARAMETERS.md`, `docs/GSP_FIRMWARE.md`, `docs/KERNEL_COMPAT.md`, or a registry/profile source), computed from each commit's changed-file list. Unmarked commits are RM API answering, NVML, Kepler/GV100 analysis, docs or test work.

```text
8d2d3377 gv100/hbm: raise the precharge time to stock's 20 clocks on 16 GB V100s (#2829)  [surface]
994d34fa gv100/hbm: let the step down after an ECC error reach the memory PLL (#2827)  [surface]
ba4e60dc docs: enforce future GPU contributor map and architectural review (#1292)
a77ceced tools/vm: enforce strict JSON, reject teardown_unconfirmed verdicts, and record suite skips (#2658)
64257aa1 rmapi: answer GPU_GET_UUID_INFO from the attached GPUs (#2834)
3b0137d4 rmapi: report the load-time RM instance id in SYSTEM_GET_RM_INSTANCE_ID (#2838)  [surface]
47c9f7c5 rmapi: record that GET_WATCHDOG_INFO reports no initialized watchdog (#2837)
e624bf72 docs: name the open loop clocks of a GV100 as a stock divergence (#2831)
955fdcef fifo: decode Kepler 0x1100 bus interrupt pending bits 0xe (#2839)
5e2dded3 gpu: decode three Kepler register 0/1 status flags (#2840)
e3006cd6 rmapi: answer GR_GET_SM_ISSUE_THROTTLE_CTRL from GSP-RM's static list (#2836)  [surface]
cb6f9eef pm: s2idle_keep_gpu: take the programs' clock boosts back for the sleep (#2822)  [surface]
b429ac29 semaphore surfaces: end a wait with an error when the GSP-RM session ends (#2754)  [surface]
1f3f9480 rmapi: answer GPU_GET_RECOVERY_ACTION on the kernel side of GSP GPUs (#2835)  [surface]
6234b5ac mmu/vram: use stock 580.178.04 reserve for total_mem on 7,680 MiB ECC GP104 (Tesla P4) (#2841)
bcd76d97 gpu/display_outputs: fix NV_ERR_BUFFER_TOO_SMALL to 0x02 (not BUSY_RETRY 0x03) (#2843)
690778ec gpu: encode three Kepler 0x8b/0x8c MMIO read-modify-write updates (#2845)
2f54edcf rmapi: answer the client handle and privilege queries (#2815)
b7730748 rmapi: give CUDA the SM errors of its context (0x83de030c) (#2832)
319579fa gpu/pmu: measure the GV100 rail before and after runtime voltage steps (#2833)  [surface]
8f344661 gpu: encode three Kepler MMIO writeback register operations (#2844)
f9659c26 gpu/pmu: read a GV100 cooler's status row (#2847)
d6d7cc66 rmapi: answer a wrong cooler mask and byte 0 of the fan status like stock (#2848)
230258ee rmapi: decode VBIOS thermal channel table for 0x2080853a and 0x2080853b (#2006)  [surface]
c62635e9 rmapi: answer the GM107 throttle reasons, thermal events and P2P self entry as stock (#2849)  [surface]
7d257784 semaphore surfaces: perform an advance once when its waiter stays after a session end (#2850)  [surface]
f3407354 docs: say what a GV100 memory clock step does during BAR1 access (#2851)
bab07e54 rmapi: report the rated memory clock of a V100 (877000 kHz) to CUDA as stock does (#2852)
c9b5f64b rmapi: read the reference points of a GM107 after the older VBIOS reads (#2853)  [surface]
9a4cba28 gpu/gv100: raise the rail before a clock above 1290 MHz after a hot spell (#2854)  [surface]
60da0041 gpu/pmu: try the GV100 voltage raise of the start again after a lost command (#2842)  [surface]
5a607bff docs: SD-199, a GV100 that is alone gets no NVLink PLL or PHY start (#2856)  [surface]
64738ef0 modeset: match ALLOC_DEVICE rmDeviceId by RM deviceInstance (0x00000205) (#2530)  [surface]
b0848b20 tests: add stock replies of a Tesla P40 recorded by greg-a-atkinson (#2857)
da4f257e gpu: add resolved Kepler GK10x HAL slot map from 470 oracle (#2858)
fed45e5c gp104: add durable recovery-slot and cold-POST DMA reservation lifecycle (Part 2/3) (#2753)  [surface]
e5d10aa7 fifo: on Maxwell, wait for the running grid before a group is torn down (#2535)  [surface]
4125e4c0 docs: SD-199 says what was measured and what is expected (#2866)
52a13be3 rmapi: set gpuFlags bit 4 of GPU id info for a Quadro (#2859)
d4855e98 tools: add driver_bench, a stock-vs-nvdriver benchmark anyone can run (#1644)
b3681b15 rmapi: answer NVD_GET_TIMESTAMP from the CPU clocks (#2862)
3aff1eb7 gsp_route: answer FB_GET_INFO HEAP_RECLAIMABLE on the CPU (#2860)  [surface]
e25cdaec gv100/hbm: no memory clock step while the precharge time is not confirmed (#2855)  [surface]
5e87a803 rmapi: answer the VGX caps and the NVENC V2 caps of a V100 as stock does (#2846)  [surface]
fc04e7b0 ga10x_gsp: spin up to 1 ms for a GSP-RM reply when nobody waits for the lock (#2861)  [surface]
4954de48 rmapi: answer GPU_GET_VIDEO_LINKS with fewer than two attached GPUs (#2863)
b2ceb3e9 le: idx::copy and idx::zero move 8 bytes per step (#2865)  [surface]
d7699173 fifo: on Pascal, wait for the running grid before a group is torn down (#2868)  [surface]
e9977982 mmu: verify Kepler MMU v1 encodings against 470 UVM oracle (#2867)
e00d8a2c gv100: keep power polling after a cut-off reading, and do not jump a lowered power ceiling (#2871)  [surface]
40f981f9 tests: give the grub menu test an empty stdin (#2873)
6d6fc771 gp100: read the devinit plan's regions by reference in source_end() (#2874)
2b37c032 rmapi: publish a copy-engine map or L2 geometry from a retry that reads more (#2870)  [surface]
601a2624 rmapi: answer VGPU_GET_VGPU_VERSION with the served release's range (#2864)  [surface]
98c50c99 gpu/gm107: boot FECS/GPCCS non-securely from netlist 0x1147e08 (#1337) (#1822)  [surface]
a50e0e38 gv100: report a clock request that the rail holds under a power limit (#2876)  [surface]
8002c3c9 ioctl_capture: per-process output files, class-sized RM_ALLOC params, locked records (#1938)
e6643d12 tests: kernel-unit: fix the host/test clock race that fails 76 tests on master (#2878)  [surface]
066d4b80 rmapi: PCIE_GEN_INFO follows stock's strap words on GM107..GV100 (#2879)  [surface]
8bfbc046 mmu: add offline Kepler V1 page table update and rollback model (#2877)
ae444d41 gpu: add Pascal PMU I2C RPC codec, carve validation, and FBQ/ACR-unload/SEC2 helpers (#2716)  [surface]
2de2fda6 gp100: wire the recorded P100 clock-domain answers into RM (#2869)
a51dc53f gpu/pmu: lower the GV100 rail when a lower clock is asked for (#2892)  [surface]
bf36b260 tests: run the ac_unplug end-to-end cases concurrently (#2880)
d5f4252f gpu: GM107 shows the SYS clock as the video clock, like stock (#2898)  [surface]
5e4f2801 fifo: enable Maxwell channels with bit 10, not bit 8 (#1337) (#2887)  [surface]
65bc42c7 drm: enforce 64-byte pitch alignment on explicit-BL FBs and primary planes (#2788)  [surface]
55598acb uvm: add Kepler host pushbuffer methods verified against 470 source oracle (#2897)
d0ca39ac rmapi, inforom: implement Pascal 0xc0e1 ECC class controls and InfoROM ECC v4.1 reader (#2015)  [surface]
3d1a2817 tests: run the dev-loop script tests concurrently, slowest first (#2906)
19746a48 rmapi: check GPU_GET_GID_INFO's MODE for R620 callers on 580 GSP-RM (#2912)  [surface]
349c347e rmapi: refuse FIFO_GET_USERD_LOCATION past Turing to R620 callers on 580 GSP-RM (#2913)  [surface]
25a32395 pmu_bringup: keep the GV100 input limits after a failed power read (#2830)  [surface]
09f854cf rmapi: answer R620's FB_GET_REMAPPED_BANKS to unprivileged R620 callers on 580 GSP-RM (#2915)  [surface]
c7534503 rmapi: check BIF_GET_DATA's paramSize for R620 callers on 580 GSP-RM (#2914)  [surface]
9d2fcdbc rmapi: free a channel's physical channel with the channel (#1151)
f1a8d0c8 modeset, nvidia: wake sleeping HDA codecs before setting ELD audio caps (#2791)  [surface]
5ccd5305 rmapi: answer the clock samples of nvidia-smi on GP100 too (#2901)
a5673756 gr: read and clear the SM errors of a GP100 where a GP10x has them (#2904)
cc46219c rmapi_engine: read back that the channels of a P100 are unbound before their memory is freed (#2908)  [surface]
95026521 runtime: flush the bus twice after a TLB invalidate on GP100 (#2905)  [surface]
d901b34f pascal: undo a failed start's fault interrupt and memory clock (#2903)  [surface]
c479d368 rmapi_engine: refuse a channel on a P100 copy engine that has no hardware behind it (#2890)  [surface]
4c1f58dc rmapi_engine: wait once, not per group, for a hung preempt when a Maxwell or Pascal runtime ends (#2891)  [surface]
77d726c2 rmapi: FB_FLUSH_GPU_CACHE evicts system memory on Maxwell, Pascal and Volta (#2893)
d2c09171 gp100_cold_devinit_pio: refuse every bus-fault word, not only 0xbadf (#2894)
8d6632c8 gp100_cold_post: say in the log and the docs how a cold P100 starts (#2895)  [surface]
755f8412 tools: let three CUDA reference programs run on GPUs before Volta (#2910)
d4ae414a tools: let the CUDA programs for two GPUs run before Volta (#2919)
b2bf46af rmapi: give GP100 stock's thermal devices, channel words and event mask (#2922)
52990ca6 rmapi: answer the utilisation samples of NVML on Maxwell and Pascal (#2911)  [surface]
0835dcb7 rmapi: answer 0x12b with the peer ids of the links that exist (#2920)  [surface]
658a916d tools: build the native hello kernel and the P106 benchmark for the GPU at hand (#2917)
51b3ecd1 gpu/gp100_clock_plan: the P100's P0 clocks from its own VBIOS (#2902)
c106cfdf gpu/gp100_secure_boot: lay out and write the video memory a GP100's signed start needs (#2907)
eccd227a uvm: drive Pascal's replayable fault ring (#2900)  [surface]
fa9d3518 gv100/pmu: send the P-state tables with stock's levels and flags (#2925)
e9264ab5 rmapi: give GP100 stock's sample period of the video engines (#2923)
75e4129a rm: name the engine, client and access of an MMU fault on Pascal (#2921)  [surface]
8c71c4c4 rmapi: build the pending-free list without a table pass per entry (#2909)
abf199e9 rmapi: evict unmapped video memory, on GV100 and on GPUs with GSP firmware (#618) (#2759)  [surface]
988ede94 docs: baseline of a Tesla P100 on the stock driver (#2924)
e5cc321e rmapi: give GP100 its stock class list (#2918)
b653443c rmapi: list the supported clocks of a Tesla P100 (#2930)
e1ce5c2e adapter_start: fix an unused variable warning in the EDU guest build (#2932)  [surface]
1387fa9a rmapi: number the SMs of a Tesla P100 as the stock driver does (#2889)  [surface]
afacf313 docs: fix the duplicate SD-248 that fails the offline tests on master (#2939)
0585bf7d rmapi: answer GET_COMPUTE_POLICY_CONFIG with the caller release's policies (#2916)
68e4c3c6 uvm: move mapped CUDA memory of idle programs to system memory and back (#2760)  [surface]
c6969206 legacy ACR: reset the PMU of a P100 that gp100_cold_post started (#2896)  [surface]
5dd5c4e5 gr: report and clear the shader ECC errors of a GP100 (#2940)
7fd3baf1 gpu/gp100_operating_point: move a P100 to a clock point through the PMU's firmware (#2941)
3f0fff6a ga10x_scrub: a ring of 4096 entries as stock's, without longer waits behind it (#2942)  [surface]
cd521fa1 tests/vm: run the GP100 first open in the QEMU guest (#2931)
c1bdb525 gpu/pmgr_i2c: do not start a transfer on an I2C port the CPU may not write (#2936)  [surface]
c6376018 tools: judge a Maxwell or Pascal first open by the driver's notes, and do not unbind a GPU that is open (#2927)
9ccf121c gp102: wire ChipId::Gp102 into Pascal PMU cold-POST admission (#2926)  [surface]
45c2454d rmapi, gsp_route: NVML process lists look only at what was asked for (#2933)  [surface]
b749144b uvm: give /dev/nvidia-rs-uvm the device number of stock's nvidia-uvm (#2934)  [surface]
ebd279da rmapi: answer the client's system queries from CPU-RM state (#2814)
c7ab9d47 fifo: write Maxwell runlist entries in the layout GM107 reads (#1337) (#2944)  [surface]
7396145f rmapi: give a Tesla P100 its own power policy table (#2947)
e7edb319 rmapi: do not report ECC counts that nobody read on Pascal (#2946)
a03e4123 gsp: reuse pci_config_mirror_for_family in build_r620_system_info (#2948)  [surface]
107c1110 gp100_cold_post: start a P100 again after a system sleep took its power (#2943)  [surface]
```

The surface-touching commits that matter most to this review are the module-parameter and cold-POST ones: `cb6f9eef` (the suspend option docs and `pci_driver.c`), `e25cdaec` (`gpu_owner.c`), `fed45e5c` (a GP104 cold-POST DMA reservation lifecycle), `8d6632c8` (`gp100_cold_post` docs), `9ccf121c` (GP102 into Pascal cold-POST admission), and `107c1110` (the P100 sleep retry). Every other `[surface]` commit is GSP routing, PMU bring-up, RM engine or kernel-adapter work that leaves the cold-POST admission set unchanged at the level this review cites.

Post-review drift (measured): handoff-time freshness checks (`python3 -B scripts/check-nvdriver.py`, and `--verify-only --expect 107c1110a4d2defad8a6c8e91f38e81ead25d367`, which reports `FAIL` once the tip moves) recorded the live upstream tip advancing past this review identity through `e78f3da3647dcd221775305afb6be592a2c27817` to `b8ff7d9787362ec8442b7be63717633245f46a73`, the latest tip observed at the final pre-commit check (observed, not pinned; the tip is expected to keep moving). This review's current-upstream statements are current as at `107c1110a4d2defad8a6c8e91f38e81ead25d367` and historical for anything past it; the review identity remains a label, not a pin, and a re-run at the then-live tip is the next reader's step.

## Open question rows this review surfaces

These are questions, not rulings. Nothing below fabricates an owner or a resolution.

| ID | Question | Evidence state |
| --- | --- | --- |
| G1-Q1 | Which exact 16 GiB Ada AD10x product is the product cell, and does any matrix row ever name it? Currently no verified result names a 16 GiB AD103 part. | inspected (`docs/GPU_SUPPORT_MATRIX.md` Ada rows) |
| G1-Q2 | Do the analysis snapshots that this engine tree has quoted from nvdriver carry a recorded upstream SHA, or are they unpinned excerpts? Snapshot-provenance question, kept open. | unverified |
| G1-Q3 | The preflight package records the full identity chain through `107c1110a4d2defad8a6c8e91f38e81ead25d367` (label, not a pin) and says it makes no current nvdriver behaviour claim. Is the earlier gap to be re-stated at the new identity, or left as the package's own historical label? Not a contradiction. | inspected (`openspec/changes/driver-offline-preflight/design.md` Open gaps; `traceability.md` Named gaps) |
| G1-Q4 | Does any G0 preflight refusal depend on a module parameter or cold-POST behavior? The preflight is dispatch-free and driver-identity only, so no, but the boundary is worth a ruling if the ladder later reuses this review. | inspected (preflight `proposal.md`, `design.md`) |
| G1-Q5 | The matrix's Ada core/CUDA dials rest on the named boards' reports; is a 16 GiB AD103 part ever added to a G2/G3 cell, or does the ladder stay on the Pascal control cell until a separate Ada window is approved? | unverified (no decision present in the plan) |

## Non-claims

- No install, no module load, no device run, no CUDA initialization, no transfer.
- No performance claim of any kind; no comparison to the stock vendor driver.
- Nothing here qualifies any hardware target. Neither the current-upstream matrix nor the historical cold-POST function qualifies the 16 GiB Ada product GPU, and a Pascal result is not transferable to the Ada target (D-REV-3).
- No approval of the alternate-driver contract, no lift of the D-LI-07 HOLD, and no owner or expiry is asserted anywhere in this review.
- The review identity is a label, not a pin and not a version; a later tip invalidates current claims for current use and requires a re-read at the new identity.
