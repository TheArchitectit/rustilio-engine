# CI runner and infrastructure for an nvdriver acceptance lane

Sanitized 2026-12-25 (D-REV-1): host identity, absolute paths and machine-topology/hardware-inventory identifiers replaced with [bracketed] placeholders; unredacted original in the local infra-info drop at research/04-ci-runner-infra.md.

**Date:** 2026-12-23
**Status:** research and design only. Nothing in this document was applied to
either repository, and no host, GPU, driver, kernel module, package or
container was touched.
**Engine repository:** the engine checkout, branch
`research/alternate-driver-support`, HEAD `7e0de4e`.
**Infrastructure repository (read-only):** the infra-info checkout, branch
`work/rustilio-lane`, HEAD `325374f`.
**nvdriver reference (historical):** `1980a84`, a historical shallow clone in an
external checkout (not tracked, not a pin).
**Question:** what does it take to run the engine's existing CUDA acceptance
gate against the clean-room `nvdriver` kernel module on a CI runner, and which
host shape is safe enough to do it unattended?

## Bottom line

A safe nvdriver acceptance lane is a **disposable VFIO guest with exactly one
assigned GPU on a single-tenant, headless GPU host** — never bare metal — that is
**not** the personal development machine, **not** `[ci-node]`, and **not**
`[ci-cpu-host]`. The guest kernel runs the `nvidia_rs` kernel module. The lane
runs only NVIDIA's stock 580 userspace plus CUDA 12.8 NVRTC inside a container,
exposes exactly three device nodes to that container, and runs a
single repo-scoped runner with a distinct `gpu-nvdriver` label and concurrency
1. The acceptance gate is the command the engine already documents ---
`cargo run --locked --release --features cuda -- check-cuda 0` --- and the only
passing result is exit 0 with the exact line
`CUDA parity PASS (atol=0.00001, rtol=0.00001)` (`f32` display of the `1e-5`
constants; `1e-5` never matches). No retry, no fallback, no "green"
from a run that did not execute device code.

The bare-metal, module-at-boot-on-the-host shape that the earlier draft of this
document was written around is **research only**: it is not an approved
execution shape, and no driver install or module load happens outside the guest
(the hardware envelope in [`docs/GPU-PLAN.md`](../../GPU-PLAN.md); D-REV-3). The
stock vendor driver remains the P5.1a/b control. nvdriver is the lead
engineering target by priority, not an approved execution path: execution stays
HOLD/BLOCKED on approved hardware and approvals.

Swapping the GPU driver on a shared runner is unacceptable for one structural
reason and several consequences of it: **a kernel module is host-global and
cannot be namespaced, containerized or scoped to a job**. Loading `nvidia_rs`
unloads the stock driver for every process on the machine, changes device nodes
and `/sys/module` names, and survives the job that triggered it. On a shared
runner that means other repositories' jobs, interactive users, a desktop
session, or a model server lose the GPU mid-flight; a failed unload can livelock
the host; and a bring-up bug can leave the card unusable until a power cycle
that no unattended job is allowed to perform. The nvdriver project says this
itself: test on a dedicated or disposable machine, prefer a VFIO VM, and never
run the live validation gate on a shared or personal host (README.md:103-105,
CONTRIBUTING.md:145).

Three findings drive the design:

1. **The current rustilio lane cannot host this gate at all.** [ci-node] is a
   diskless CPU node with no GPU; the image has no NVIDIA userspace, NVRTC or
   kernel headers; and the runner is a container that neither loads modules nor
   receives `/dev/nvidia*` (engine `docs/ci.md`:11-23;
   `ops/ci/runner/Containerfile`:12-88; infra `[ci-node]-runbook.md`:12-18).
2. **The development host's two cards are the cold-POST exclusions.** A GP102
   cell and the named GP104 exception are the two cards;
   `pascal_cold_post_unverified` refuses both (nvdriver
   `MODULE_PARAMETERS.md`:30). A lane must cold-boot unattended, so those cards
   are for manual, warm-handoff evidence in a disposable VFIO guest on approved
   hardware, not the lane.
3. **The container needs the module's nodes and the stock userspace, not the
   module.** With `runtime_engines=1`, `nvidia_rs` claims the standard 195 nodes
   and presents `/sys/module/nvidia` and `/sys/module/nvidia_uvm` as links to
   itself; `nvdriver-devnodes.service` bind-mounts `/dev/nvidia{ctl,0,-uvm}`
   over the misc nodes (nvdriver `rmapi_node.c`:15539-15633,
   `uvm_node.c`:1730-1763, `install.sh`:609-612; `HANDOFF.md`:843-845). Those
   three nodes plus the stock 580 userspace are the whole contract, and
   `cudarc`'s dynamic loading works unchanged.

What this document does **not** claim: that `check-cuda` passes on any Pascal
card under nvdriver at any run-start identity. No such run exists in either
repository. (The design was reviewed at historical `1980a84`; that SHA is
history, not a pin.) The
Pascal cells in nvdriver's own matrix are partial, and on `master` `2294243b` a
GTX 1060 3 GB reached `nvidia-smi` but failed CUDA context creation with error
999 (`docs/GPU_SUPPORT_MATRIX.md`:73). The lane exists to produce that evidence
honestly, not to assume it.

### Evidence labels and key facts

`inspected` = read at the cited commit; `measured` = a number from a cited run
(this document measured nothing); `inferred` = derived from inspected facts;
`unverified` = no source read here establishes it. Claims are cited where they
are used; this table is the short index for the L-references.

| # | Fact | Source | Label |
|---|---|---|---|
| L1 | The rustilio lane, image, workdir, credential path and `rustilio:1` inventory | engine `docs/ci.md`:11-23; infra `scripts/[ci-node]-lane-runner-start.sh`:63-66; `install-[ci-node]-lanes.sh`:24 | inspected |
| L2 | The image has Rust/Node/gitleaks/openspec but no CUDA, NVIDIA userspace, NVRTC or headers | engine `ops/ci/runner/Containerfile`:12-88 | inspected |
| L3 | [ci-node] has no GPU; `[ci-cpu-host]` has no NVIDIA hardware | infra `[ci-node]-runbook.md`:12-18; `gpu-ci-fleet.md`:67-70 | inspected |
| L4 | The gate needs `libcuda`, NVRTC 12.8, a device, and the exact PASS line | engine `README.md`:29-52; `src/cuda.rs`:18-67; `src/main.rs`:176 | inspected |
| L5 | nvdriver runs the unmodified userspace; 580.178.04 is the baseline; `driver_version` pins another 580.x | nvdriver `README.md`:9-11; `GPU_BRINGUP_GUIDE.md`:40-44 | inspected |
| L6 | `pascal_cold_post_unverified` refuses GP102 and the named GP104 exception | nvdriver `MODULE_PARAMETERS.md`:30 | inspected |
| L7 | `runtime_engines=1` claims the standard 195 nodes and creates the nvidia/nvidia_uvm sysfs links; the devnodes unit bind-mounts the stock names | nvdriver `rmapi_node.c`:15539-15633; `uvm_node.c`:1663-1732; `install.sh`:595-612 | inspected |
| L8 | Tokens are minted from App 2550930 on the host and passed by env name; credentials snapshot per instance | infra `[ci-node]-lane-runner-start.sh`:77-110 | inspected |
| L9 | The budget loop only manages `devgate-runner*`; a GPU runner must not carry a CPU label | infra `runner-budget.sh`:74-106; `gpu-ci-fleet.md`:22-35 | inspected |
| L10 | No Pascal `check-cuda` run exists; the matrix marks Pascal CUDA partial | nvdriver `GPU_SUPPORT_MATRIX.md`:40-43, 73 | inspected |
| L11 | `AUTO_TUNE=1` is the installer default and can panic or reset a marginal card | nvdriver `README.md`:31-33; `AUTO_TUNE.md`:3-17 | inspected |
| L12 | `[workstation]` is not a CI host; its GPU runner was deregistered | infra `2026-12-12-biteclub-gpu-reregistration.md`:100-112 | inspected |
| L13 | [ci-node]'s work root is a 96 GB tmpfs; its container store is on NFS | infra `[ci-node]-runbook.md`:405-419 | inspected |

## 1. Current state

### 1.1 The rustilio lane, exactly

The lane is a fixed base runner on the diskless CI node:

| Property | Value | Source |
|---|---|---|
| Host | `[ci-node]` (diskless internal CI node, internal VLAN, local-only) | infra `ci-fleet/[ci-node]-runbook.md`:12-18 |
| Runner name | `[ci-node]-rustilio` | engine `docs/ci.md`:12; infra `scripts/[ci-node]-lane-runner-start.sh`:105 |
| Labels | `self-hosted`, `Linux`, `X64`, `ci-runner`, `fleet` | engine `docs/ci.md`:13; `ci.yml`:27 |
| Image | `localhost/devgate-runner-rustilio:local` | engine `docs/ci.md`:15 |
| Work dir | `/_work/rustilio` (tmpfs) | engine `docs/ci.md`:16; infra `scripts/[ci-node]-lane-runner-start.sh`:107-110 |
| Credential snapshot | `/var/lib/devgate/runner-config/rustilio` (NFS root) | engine `docs/ci.md`:17; infra `scripts/[ci-node]-lane-runner-start.sh`:108-110 |
| Inventory | `rustilio:1` (base only) | infra `scripts/install-[ci-node]-lanes.sh`:24 |
| Unit | `[ci-node]-lane@rustilio.service` (system manager, `Restart=always`, `TimeoutStopSec=60`) | infra `scripts/systemd/[ci-node]-lane@.service` |
| Runner payload | `/var/lib/devgate/runner-2.339.1` (`bin` + `externals/node24`, read-only mounts) | infra `scripts/[ci-node]-lane-runner-start.sh`:119-127; runbook:458-470 |

The wrapper is deployment glue: it mints a fresh registration token from the
fleet App on every start, passes it to podman by environment-variable *name* so
it never appears in `ps` or `systemctl status`, creates the per-instance work
and credential directories mode `1777`, and mounts the shared runner payload
read-only. Rustilio deliberately does not get the podman socket
(`[ci-node]-lane-runner-start.sh`:154-171`; the test asserts the socket does not
leak, `test-[ci-node]-lane-runner.sh`:149-150`).

### 1.2 What the runner image contains (and does not)

`ops/ci/runner/Containerfile` is additive over the pinned
`actions-runner` digest: build tools, Node 20.20.2, gitleaks 8.30.1, Rust
1.100.1 with rustfmt/clippy, openspec 1.14.3, and a build-time assertion on
every required version (lines 12-88). It carries **no** NVIDIA userspace,
`libcuda`, NVRTC, CUDA toolkit, kernel headers, `dkms` or `mokutil`. That is
correct for the CPU gate: `cudarc`'s dynamic loading compiles the `cuda`
feature without the libraries, and no device code runs. The image is built on
`[ci-cpu-host]` and loaded into [ci-node] with `podman save | ssh | podman load` because
[ci-node]'s podman store is not reachable (`docs/ci.md`:38-43).

### 1.3 What the workflows do

`ci.yml` runs a toolchain probe, then `scripts/check-local.sh`: formatting, both
test suites, Clippy with `-D warnings`, the optimized all-feature build, and the
three CPU fixture CLI checks (`check-local.sh`:5-12). `--all-features` compiles
the `cuda` feature but executes no device code. The other five workflows
(`specs`, `secret-validation`, `drift-scan`, `guardrails-compliance`) are
process gates on the same label. The lane therefore proves that the engine
builds with CUDA and the CPU reference passes; it does not prove that `libcuda`
loads, a device is visible, NVRTC compiles, or GPU parity holds
(`docs/ci.md`:50-54).

### 1.4 What the CUDA acceptance gate actually needs

The gate is `cargo run --locked --release --features cuda -- check-cuda 0`
(`README.md`:33-38). Tracing the code gives the exact dependency list:

1. `cudarc::nvrtc::sys::is_culib_present()` must succeed, or the command stops
   with "CUDA NVRTC is not loadable" (`src/cuda.rs`:20-22). NVRTC 12.8 is the
   documented requirement (`README.md`:31).
2. `cudarc::driver::sys::is_culib_present()` must succeed, or the command stops
   with "CUDA driver library is not loadable" and no CPU fallback
   (`src/cuda.rs`:57-60).
3. `CudaContext::new(0)` must initialize the device and `ctx.name()` and
   `ctx.compute_capability()` must work (`src/cuda.rs`:61-66).
4. NVRTC must compile the embedded kernel for `compute_61` on GP102/GP104
   (`src/cuda.rs`:66). The engine has only ever *assembled* `sm_89` offline;
   the README says device JIT and GPU launch are "not yet verified"
   (`README.md`:44-45`).
5. The module must load, a stream must be created, and the three kernels
   (`matvec_f32`, `relu_f32`, `add_input_f32`) must be found and launched
   (`src/cuda.rs`:67-76`).
6. All the numeric and token-parity checks must pass, ending with the literal
   `CUDA parity PASS (atol=0.00001, rtol=0.00001)` (`src/main.rs`:176`).

On an nvdriver host, requirements 1-3 add a second layer: the stock
`libcuda.so` is unchanged, but it must be able to reach the *Rust* kernel
module. That needs:

- `/sys/module/nvidia/initstate` == `live` (libcuda and NVML check it);
- `/sys/module/nvidia_uvm/initstate` == `live` (the `cuInit` probe checks it);
- `/dev/nvidiactl`, `/dev/nvidia0`, `/dev/nvidia-uvm` present and openable;
- `/proc/driver/nvidia/params` readable, with `ModifyDeviceFiles: 0`;
- no stale stock node (for example a leftover `240:0` `/dev/nvidia-uvm`) and no
  stub `libcuda.so` earlier on the loader path.

Those are the failure modes nvdriver documents in `docs/INSTALL.md`:373-405 and
the reason its `rmapi_namespace_launcher.py` exists. The lane must satisfy them
*without* a per-process mount namespace if the gate runs in a container.

## 2. Host options

The candidate hosts fall into five shapes. The table is the decision; the
prose after it records why each row got its verdict.

| Option | GPU available | Blast radius of a driver swap | Cost | Enrollment | Verdict |
|---|---|---|---|---|---|
| **[ci-node]** (diskless CI node) | No GPU; none listed (L3) | Would affect the only CI node for 19 lanes; diskless NFS root, no module build path | Already paid for | Existing `[ci-node]-lane@` wrapper and App mint | **No.** Cannot host the gate; do not add a GPU lane here |
| **`[ci-cpu-host]`** (podman/CPU host) | No NVIDIA hardware (L3) | Would affect the hub, 19 lane runners and the container store | Already paid for | Existing quadlets | **No.** Nothing to bind; wrong tier |
| **Development host** (GP102 + GP104 Pascal cells, stock NVIDIA proprietary driver, [host-kernel]) | Yes, but the two cards are the cold-POST exclusions (L6) | Kills the desktop/other GPU users; a failed unload can wedge the machine; the owner must approve reboots | Sunk | New runner would need a new label and a host-level module load | **No.** Out of envelope for any device run, manual or unattended: no shared or desktop host and no bare metal. Historical reasoning only |
| **New dedicated GPU host** (headless, single tenant) | Buy a verified Pascal card (GTX 1070/P4) or reuse one | Contained: one host, one card, one runner; BMC/IPMI recovery | ~$300-700 used, inferred market estimate | New repo-scoped runner `gpu-nvdriver`, new unit, same App mint | **The substrate, not the execution shape.** The gate runs in a VFIO guest on it, one assigned GPU; a module loaded at boot on this host is research only |
| **VFIO/disposable VM on a dedicated host** | One GPU passed through; host keeps an iGPU or second card | Guest panic is bounded; host stays up; recreate the VM | Host cost + IOMMU setup | Runner inside the guest, same label | **The only approved execution shape** where approved hardware and approvals exist; one card at a time, never bare metal (nvdriver `GPU_BRINGUP_GUIDE.md`:96-127) |
| Existing `[workstation]` (the 16 GiB Ada product GPU) | Ada, not Pascal; and it is not a CI host (L12) | Policy already moved all CI off it | N/A | N/A | **No.** Reopening it contradicts an owner decision |
| Existing `[host-2]` (the GP104 cell + [gpu-class]) | Pascal, but paused for maintenance (infra `gpu-ci-fleet.md`:109-116) | Unknown; shared with other lanes when live | N/A | Needs re-registration and relabeling | **Unverified; do not plan around it** |

### 2.1 Why not [ci-node]

[ci-node] is right for CPU gates and wrong for a driver gate. It has **no GPU**: the
runbook's hardware inventory (server model, CPU count/model and RAM) is
recorded in the external infra-info checkout; only the host class is cited
here; no NVIDIA device appears in the boot, container or health sections
(`[ci-node]-runbook.md`:12-18, 26-38, 426-456). It is **diskless and NFS-rooted**,
so a module build needs headers and a writable `/lib/modules` on a root designed
to be reimaged by reboot. It is the **shared CI node for 19 lanes**, so a driver
swap or GPU hang takes every lane down. Its wrapper has no device or module
contract. Extending the wrapper is possible (section 9); reason one is fatal.

### 2.2 Why not `[ci-cpu-host]`

`gpu-ci-fleet.md`:67-70 calls `[ci-cpu-host]` the CPU leg with "no NVIDIA hardware". It is
also the podman host, the hub, and the elastic spare pool. A driver swap would
affect the container store and every runner, and there is no GPU to bind.

### 2.3 Why not the shared development host

It fails the unattended test on every axis. It is personal/shared, and nvdriver
says hardware experiments belong on a dedicated or disposable machine
(`CONTRIBUTING.md`:145`). A swap is visible to the user: `AUTOLOAD=1` blacklists
stock and loads `nvidia_rs` at boot; `AUTOLOAD=0` changes the GPU for the
current boot and lets stock return later. The two cards are the cold-POST
exclusions (GP102 and the named GP104 exception, L6), and the named GP104 exception report is a warm handoff.
Recovery needs a human: nvdriver's rules forbid an agent from issuing
`reboot`/`poweroff`, forbid sysfs GPU resets, and require a human decision
before an experiment whose failure mode is "stock cannot initialize the card
afterwards" (`AGENTS.md` section 2). Other GPU users also change clocks, power
and VRAM; in the BiteClub incident a model service held 15,743 MiB of 16,376
MiB and the GPU job died with an out-of-memory render error
(`2026-12-12-biteclub-gpu-reregistration.md`:60-75`). A parity failure caused by
someone else's workload is not evidence about nvdriver. It is also not an
execution host for a manual run: under the current envelope the warm handoff,
dmesg capture and first `check-cuda` run happen in a disposable VFIO guest with
exactly one assigned GPU on approved dedicated hardware with the owner present,
never on the desktop or a shared system (D-LI-05 and the hardware approvals
remain open).

### 2.4 The recommended shape

**Phase 0 (now): design and paper review only; no execution.** A first manual
evidence run is HOLD/BLOCKED until approved hardware and approvals exist. When
they do, it happens in a disposable VFIO guest with exactly one assigned card on
approved dedicated hardware, owner present; capture the section 7 bundle there
and enroll no runner. It answers "does `check-cuda` pass at all on Pascal?"
before any infrastructure is bought, without loading a module on a desktop or
shared system.

**Phase 1 (the lane, research-only until approved): a dedicated headless host
whose gate runs in a disposable VFIO guest with one verified Pascal card.** A GTX
1070 (GP104) or Tesla P4 (GP104) is named in the cold-POST parameter text as
verified, and GP104 is the compute-capability-6.1 target. The host has no
desktop, no other GPU users, a BMC or smart plug, a serial console, and a pinned
kernel. The guest kernel loads the module, one runner lives in the guest, and the
gate runs in a container there. A bare-metal host that loads `nvidia_rs` at boot
is retained only as the historical research design in this document; it is not an
approved execution shape, and any driver swap stays research-only, VFIO-only,
one card at a time, never on a shared or development host.

**Phase 2 (promotion of the same shape): the VFIO guest hardened and made
blocking.** The runner is already in the guest, so a failed run is a VM recreate,
not a host power cycle; a guest panic exits cleanly, a guest hang is bounded by
the runner's wall-clock timeout, and the host kernel is not tainted
(`GPU_BRINGUP_GUIDE.md`:12, 96-127`). This belongs after Phase 1 proves the gate
on three consecutive green runs, a complete evidence bundle and a recorded D-5
decision; none of those exists today.

### 2.5 Cost, stated honestly

These are **inferred estimates, not quotes**: a used GP104 card (GTX 1070 or
Tesla P4) is roughly $90-160; a headless host with 32-64 GB RAM and an SSD is
roughly $300-500; a BMC/IPMI or switched PDU is $50-200 and is part of the
recovery path, not an accessory; engineering time is 1-2 days for bring-up and
2-4 hours per kernel upgrade, dominated by Secure Boot/MOK and the first cold
boot. A cloud T4 is cheap and elastic but changes the acceptance target to
Turing and exercises a different nvdriver path (D2).

## 3. nvdriver host prerequisites for Pascal GP102/GP104

This section is the host contract. It is written for a headless, dedicated
machine; the development host can follow the same steps manually, but the
"unattended" assumptions do not apply there.

### 3.1 Hardware and firmware

- **GPU.** A Pascal card with compute capability 6.1. GP102 (the GP102 cell, Titan
  Xp, P40) and GP104 (GTX 1070/1070 Ti, P4) are the relevant dies. The gate
  is FP32 and tiny (largest fixture 257x17), so capacity is irrelevant;
  stability and cold boot are everything.
- **Cold POST.** `pascal_cold_post_unverified` (default `0`) permits GP104
  except the named GP104 exception, plus GP106-GP108, beyond the verified GTX 1070, Tesla P4 and
  Quadro P400; **GP102 and the named GP104 exception remain refused** (L6). The GP104
  field report is a warm handoff. **Use a GTX 1070 or Tesla P4 for the lane**, not the
  development host's two cards. Whether a GP102 cell cold-boots through the
  ordinary geometry probe is unverified and is the first experiment.
- **Firmware.** Pre-GSP Pascal needs the signed pack from the installed
  580.178.04 `nv-kernel.o_binary` (`gp100.fw`, `gp10x.fw`, `gp107-*` as
  applicable); `./install.sh` extracts what it finds under
  `/usr/src/nvidia-srv-580.178.04/` or `/usr/src/nvidia-580.178.04/`
  (`README.md`:81-86; `INSTALL.md`:196-200, 423-432`). If the host has another
  stock release (580.196.11 on the development host), fetch the 580.178.04
  object with `tools/fetch_580_kernel_object.sh` and extract from it. Hash the
  firmware and record it; a signed blob that loads is not proof it is the right
  release.

### 3.2 Kernel and toolchain

- **Headers for the exact kernel.** `README.md`:72 requires
  `/lib/modules/$(uname -r)/build`; on Debian/Ubuntu, `linux-headers-$(uname
  -r)` (`INSTALL.md`:11-18`). The build is out-of-tree and the vermagic must
  equal `uname -r`; a mismatch is a stop condition.
- **Rust 1.100.0 plus `x86_64-unknown-none`.** Pinned in `rust-toolchain.toml`
  (`README.md`:73-74`). Separate from the engine's Rust 1.100.1: the host builds
  the module with 1.100.0, the container builds the engine with 1.100.1. Record
  both.
- **C toolchain and Python.** `build-essential git curl python3 binutils kmod
  zstd mokutil` (`INSTALL.md`:13-18`); add `pahole` for a BTF kernel
  (`INSTALL.md`:54-58`). Some custom kernels (such as the host distribution or custom Gentoo) disable
  `CONFIG_MODVERSIONS`; the stock-module **bridges** then fail with `could not
  get modversions ... No data available` (`INSTALL.md`:419-421`). The gate does
  not need the bridges: `BUILD_BRIDGES=0` and the built-in UVM. A Clang/LLVM
  kernel needs `LLVM=1 make modules` (`INSTALL.md`:212`).

### 3.3 Userspace

The kernel module is a drop-in; the userspace is NVIDIA's. The host needs the
stock 580 userspace for the release named by `driver_version`: `libcuda.so.1`,
`libnvidia-ml.so.1`, `libnvidia-ptxjitcompiler.so.1`, `nvidia-smi`,
`nvidia-modprobe`. 580.178.04 is the baseline; other 580.x releases use
`driver_version=<ver>` (L5). Pick **one** version and make the installed
userspace, `driver_version`, firmware source and evidence agree. Mixing is a
known failure: with `driver_version=auto` and `strict_version_check=0`, a
620-series `nvidia-smi` can change the version a later 580 CUDA process sees
and `cuInit` fails with 803 (`MODULE_PARAMETERS.md`:44-46`). The GP104 field report
ran 580.196.11 userspace with 580.178.04 firmware; that is valid, but record it
as a combination. Pin 580.178.04 from the extracted installer or pin 580.196.11
everywhere; do not let the container find the host's `/usr/lib` libraries.

### 3.4 Secure Boot and MOK

Check `mokutil --sb-state` **before** installing; if `mokutil` is missing or
fails, stop, because the installer treats a failed check as "Secure Boot
disabled", skips signing, and the kernel then rejects the module
(`INSTALL.md`:89-97`). With Secure Boot on, the installer signs with
`/var/lib/shim-signed/mok/MOK.{priv,der}` or `MOK_PRIV`/`MOK_DER`
(`INSTALL.md`:100-121`); the key must be enrolled once through MokManager at the
physical console. A rebuild needs a **re-sign**; an external DKMS build does not
invoke the installer's signing path. For a headless CI host: (a) **disable
Secure Boot** during provisioning, documented as a single-tenant trade; or
(b) keep it, enroll the MOK once, keep the private key root-only, and make the
rebuild script re-sign explicitly. Option (a) is simpler; option (b) is required
by a boot-integrity policy. This is D3.

### 3.5 initramfs and boot policy

- `AUTOLOAD=0` (default) writes module options only; stock still loads at boot,
  so a failed bring-up comes back with a working desktop (`install.sh`:116-123`).
  Right for a workstation, wrong for the lane.
- `AUTOLOAD=1` blacklists `nouveau`, `nvidia`, `nvidia_drm`, `nvidia_modeset`
  and `nvidia_uvm`, points `char-major-195-*` at `nvidia_rs`, and loads the
  module from `/etc/modules-load.d/nvdriver.conf` (`install.sh`:520-554`).
  Required for the lane.
- If the distro embeds `nvidia.ko` or `nouveau` in the initramfs, rebuild it
  **before** rebooting: `update-initramfs -u`, `dracut --force --regenerate-all`,
  or `mkinitcpio -P` (`INSTALL.md`:313-327`). If stock initialized the GPU in the
  current boot, reboot once so `nvidia_rs` claims it cold (`INSTALL.md`:329`).
- `install.sh` installs to `/lib/modules/$(uname -r)/updates/nvdriver` and
  `nvdriver-devnodes.service` bind-mounts the stock names at boot (L7).
  Verify the unit is enabled.

### 3.6 Module parameters for a CI host

The installer defaults are `MODPROBE_ARGS="runtime_engines=1 pci_target=*"`,
and it prepends `uvm_sysfs_compat=1` for a standalone install
(`install.sh`:136-140`). For the lane, be explicit and narrow:

```
options nvidia_rs \
  pci_target=[BDF-0] \
  runtime_engines=1 \
  driver_version=580.178.04 \
  uvm_sysfs_compat=1 \
  idle_pstate=0
```

| Parameter | Value | Why |
|---|---|---|
| `pci_target` | the one BDF under test | bind one card; a second card is another failure surface (`GPU_BRINGUP_GUIDE.md`:16) |
| `runtime_engines` | `1` | persistent engines are what `nvidia-smi`, CUDA and UVM need; with `0`, `insmod` only registers the GPU and the first open tears the engines down (`GPU_BRINGUP_GUIDE.md`:145) |
| `driver_version` | exact userspace version | the reported string defaults to 580.178.04 (`rmapi_node.c`:314); set it to the installed userspace |
| `uvm_sysfs_compat` | `1` | presents `/sys/module/nvidia_uvm` as a link so the `cuInit` UVM probe sees `live` (`uvm_node.c`:1663-1732`; `INSTALL.md`:393-405) |
| `idle_pstate` | `0` | the gate is correctness, not power; no P-state transition during a run (default `1`, `MODULE_PARAMETERS.md`:41) |
| `compat_chardev_major` | leave `0` | with `runtime_engines=1` the module already claims the standard 195 nodes and creates the sysfs links (L7); compat is the Stage 1 desktop path and has a documented `NV_ESC_RM_ALLOC`/`EBADF` failure on at least one family |
| `AUTO_TUNE` | `0` (installer env) | the calibrator is on by default and can panic or reset a marginal card (L11); a CI host must not calibrate silicon |
| `BUILD_BRIDGES` | `0` (installer env) | no stock modules are needed; avoids the `CONFIG_MODVERSIONS` failure (`INSTALL.md`:419-421) |
| `UNLOAD_STOCK` | `1` (default standalone) | the lane must own the card; a stock driver on major 195 makes the standard registration fail with `EBUSY` |
| `BIND_DEV_NODES` | `1` (default) | creates `/dev/nvidia{ctl,0,-uvm}` at boot (L7); the container maps these |

`AUTO_TUNE=0` and `BUILD_BRIDGES=0` are installer environment variables, not
module parameters; they are in the table because they are the same decision.
`AUTO_TUNE=0 ./install.sh` persists the opt-out to `/etc/default/nvdriver-tune`
and stops/disables `nvdriver-tune.service` (`AUTO_TUNE.md`:27`). Verify the unit
is disabled, not just the variable.

### 3.7 Verification before the runner exists

Do not enroll a runner until all of these hold on a cold boot:

1. `lsmod | grep '^nvidia_rs'` shows the module, and no stock `nvidia`,
   `nvidia_uvm`, `nvidia_modeset` or `nvidia_drm` is loaded.
2. `cat /sys/module/nvidia/initstate` and
   `cat /sys/module/nvidia_uvm/initstate` both print `live` (L7).
3. `cat /proc/driver/nvidia/version` shows the nvdriver banner with the
   clean-room marker and the pinned `driver_version` (`rmapi_node.c`:1545`).
4. `test -c /dev/nvidiactl && test -c /dev/nvidia0 && test -c /dev/nvidia-uvm`.
5. `nvidia-smi -L` prints the card. If it fails with "GPU access blocked by the
   operating system", the sysfs link or `/dev` names are wrong; use the
   namespace launcher to distinguish a driver fault from a naming fault
   (`INSTALL.md`:373-391`).
6. A minimal CUDA probe passes: `cuInit(0)`, `cuDeviceGet`, a context, a 1 MiB
   allocation and free. `tools/cuda_parity_suite` is the in-tree example.
7. `hwmon` reports temperature and clocks under the `nvdriver` name
   (`MODULE_PARAMETERS.md`:53-66`); record them.
8. `dmesg` has no oops, no `Xid`, no `Devinit DMA retained`, and no
   `GSP-RM not confirmed stopped` since boot.

Only then build the image and start the runner. A runner that starts before the
GPU is healthy queues jobs that fail for the wrong reason.

### 3.8 The Pascal cold-POST caveat

The lane's central hardware risk is not CUDA; it is whether the card initializes
from a cold boot without the stock driver having touched it first. The current
documentation refuses GP102 and the named GP104 exception in the cold-POST opt-in (L6), and the
one named GP104 exception report is a warm handoff. Three outcomes are possible for a
GP102 / GP104-exception lane: the ordinary geometry probe works; the card needs stock to
POST first, so the lane must boot stock, unbind and load `nvidia_rs` (a warm
handoff, more fragile and harder to make idempotent); or the card cannot be
initialized unattended at all on the current tree. The design therefore **does
not bet on GP102 / GP104-exception for the lane**. It uses a GP104 card the parameter
text names as verified and treats GP102 as a separate manual experiment. If GP102
coverage in CI is required, the first step is a cold-boot test with the GP102 cell
assigned to a disposable VFIO guest on approved dedicated hardware, owner present,
not a purchase order.

## 4. Container strategy

### 4.1 The boundary

The boundary is simple and must not be blurred. The **host kernel** (the guest
kernel in the VFIO shape) runs
`nvidia_rs.ko`, loaded at boot and bound to the card; it owns the PCI function,
the RMAPI, the UVM device, the sysfs links and the device nodes. The
**container userspace** runs the stock NVIDIA 580 libraries, NVRTC 12.8, the
Rust toolchain and the engine; it opens the device nodes and issues ioctls. It
never loads a module, never writes `/sys`, never binds or unbinds PCI. The
container is a *consumer* of the host driver, not a place to install one. That
is the same relationship a normal CUDA container has with the stock driver;
nvdriver changes the kernel side, not the userspace ABI (L5).

### 4.2 Device nodes and sysfs: the exact contract

With `runtime_engines=1` and no stock driver on major 195, the module registers
`nvidiactl` at `195:255` and `nvidia0..N` at `195:0..N` (the standard branch,
`rmapi_node.c`:15590-15618); creates `/sys/module/nvidia` as a link to
`/sys/module/nvidia_rs` (`rmapi_node.c`:15620-15629`); creates
`/sys/module/nvidia_uvm` as a link when `uvm_sysfs_compat=1`
(`uvm_node.c`:1730-1732`); and exposes the misc nodes
`/dev/nvidia-rs-rmapi-ctl`, `/dev/nvidia-rs-rmapi-gpuN` and
`/dev/nvidia-rs-uvm`, with udev rules at mode `0666` and `/dev/char/195:*`,
`/dev/char/504:0` symlinks (`install.sh`:595-600`). The installer's
`nvdriver-devnodes.service` bind-mounts `/dev/nvidia{ctl,0,-uvm}` over those
misc nodes at boot (L7).

The container needs:

```
--device /dev/nvidiactl
--device /dev/nvidia0
--device /dev/nvidia-uvm
-v /dev/char:/dev/char:ro
```

Why `/dev/char` read-only: libcuda's node-open helper accepts a character
device under `/dev` when the corresponding `/dev/char/<major>:<minor>` symlink
exists (or can be created), and it does not compare `st_rdev` when
`ModifyDeviceFiles != 1` (`tools/rmapi_namespace_launcher.py` docstring,
lines 1-60). The host udev rules publish those symlinks. Mounting `/dev/char`
read-only gives the container the lookups without letting it create nodes.
`/proc/driver/nvidia/params` and `/sys/module/nvidia*` are kernel-global and
visible through the container's `/proc` and `/sys` mounts; podman mounts `/sys`
read-only, which is what the container needs. If a future podman hides
`/proc/driver`, bind it read-only.

This is the **primary** strategy: it uses the installer's documented path
(L7), needs no `compat_chardev_major`, and keeps the device names the stock
userspace expects. The alternative, `compat_chardev_major=1`, creates real 195
nodes via `device_create` (`rmapi_node.c`:15552-15570`) and is the Stage 1
desktop path; it is a fallback if the bind-mounted nodes do not survive podman's
`--device` handling. A third fallback is to run the gate in the guest through
`tools/rmapi_namespace_launcher.py` with no container; that is research only, not
an approved execution shape.

### 4.3 Manual `--device` versus nvidia-container-toolkit

| Aspect | Manual `--device` (recommended) | Toolkit / CDI |
|---|---|---|
| Injects | exactly the three nodes and `/dev/char` | devices, libraries and hooks chosen by the toolkit |
| Library version | the image's pinned 580 userspace | often the host's libraries |
| Reproducibility | high: image digest plus node paths | lower: CDI spec and toolkit version become inputs |
| nvdriver support | direct | nvdriver installs a CDI refresh hook adding a read-only `/dev/char` mount; the hook needs PyYAML (`INSTALL.md`:407-417`) |
| Failure modes | a missing node is a clear preflight failure | a stale `nvidia-caps` node or dead GPU handle can make `nvidia-ctk cdi generate` fail host-wide; `--device-id` works around a dead handle (`gpu-ci-fleet.md`:202-217`) |
| Evidence | the exact command line is in the workflow | the generated spec is another artifact to capture |

Choose manual: the lane's point is a pinned, auditable userspace. The toolkit is
right when the host owns the userspace and the container should inherit it;
that is the opposite of a reproducible acceptance gate. If the toolkit is used
anyway, record the toolkit version, the CDI spec digest, whether
`nvidia-cdi-refresh.service` ran, and whether PyYAML was present.

### 4.4 Why the module is never loaded in the container

A container shares the host kernel; `insmod` inside it loads into the host
kernel, not a namespace. Doing it from a job would require `CAP_SYS_MODULE` and
`/lib/modules`, race the host's boot-time load and devnodes unit, let repository
code change the host driver, and make the module's lifetime depend on a job.
The host loads the module with a systemd unit or `/etc/modules-load.d`; the
runner starts after `nvidia_rs` is healthy. The image contains no module,
headers or `dkms`, so the boundary is enforceable by inspection.

### 4.5 Privileges

The lane needs no elevated container privileges: no `--privileged`, no
`SYS_MODULE`/`SYS_ADMIN`/`SYS_RAWIO`/`SYS_PTRACE`, no
`seccomp=unconfined`, no `--pid=host`, no writable `/sys`, no `/lib/modules`
mount, no docker/podman socket (the rustilio lane already asserts the socket
does not leak, `test-[ci-node]-lane-runner.sh`:149-150`). The device cgroup allows
the three nodes; the runner user opens them because nvdriver's mode defaults to
`0666` (`rmapi_node.c`:1367`) and the udev rules set `MODE="0666"`. If a later
hardening makes them `0660`, the container needs the owning group, not root.
`--network=host` is the fleet's existing outbound-HTTPS choice
(`[ci-node]-runbook.md`:170-171`); keep it, it is orthogonal to GPU access.

### 4.6 Does cudarc's dynamic loading work unchanged?

Yes, with one condition: the libraries must be on the loader path **inside the
container** and must match the kernel module's `driver_version`. `cudarc`
0.19.10 with `dynamic-loading` does not link `libcuda`/`libnvrtc` at build time
(L4); it dlopens them at runtime, and the engine's `is_culib_present` checks are
exactly a "can the loader find it" test (`src/cuda.rs`:20-22, 57-60`). There is
no nvdriver-specific code path and none is needed: nvdriver runs NVIDIA's
unmodified userspace (L5), and the engine already refuses CPU fallback. The
condition is the trap: **do not let a toolkit stub win the loader search**. The
CUDA toolkit ships a stub `libcuda.so` under `targets/x86_64-linux/lib/stubs`;
if that directory is on `LD_LIBRARY_PATH`, `is_culib_present` may succeed
against the stub and `cuInit` fails. The image must contain the real
`libcuda.so.1` and must not contain the stub path (`README.md`:31`).

### 4.7 Image contents

The lane image is the existing `ops/ci/runner/Containerfile` plus a CUDA
userspace layer. Concretely:

| Component | Source | Why |
|---|---|---|
| actions-runner base + Rust 1.100.1 + Node + gitleaks + openspec | existing Containerfile (L2) | the runner contract must not fork |
| `libcuda.so.1`, `libnvidia-ml.so.1`, `libnvidia-ptxjitcompiler.so.1`, `nvidia-smi` | stock 580 userspace, exactly the `driver_version` | the engine and NVML need them |
| `libnvrtc.so.12` + `libnvrtc-builtins.so.12.8` | CUDA 12.8 Update 1 | the engine's NVRTC requirement; the builtins library is loaded at runtime and is easy to forget |
| `libstdc++`, `zlib`, `ca-certificates` | distro | NVRTC and the runner's dependencies |
| no kernel headers, no `dkms`, no module, no stub `libcuda` | deliberate | the boundary is enforceable |

Build the image on a host with podman and load it into the GPU host the same
way the rustilio image is loaded into [ci-node] (`podman save | ssh | podman load`,
`docs/ci.md`:38-43), or build locally if the GPU host has a reachable podman
store. Pin the base digest and the userspace version in the Containerfile; the
build should fail if `nvidia-smi --version` or `libnvrtc` reports the wrong
version, the same way the existing image fails on a Rust/Node drift
(`Containerfile`:80-88).

### 4.8 What can still fail

Four container-level failures are plausible and belong in the runbook:
(1) `/dev/nvidia-uvm` is a bind-mounted misc node, not a `240:0` node; a stale
stock node from an earlier load makes `cuInit` fail with 999
(`INSTALL.md`:403-405). (2) `/dev/char` is missing, so libcuda's node helper may
reject `/dev/nvidiactl` even though it is openable. (3) `/sys/module/nvidia` is
absent because the standard registration lost `EBUSY` to a stock driver; then
`nvidia-modprobe` and NVML report "GPU access blocked", and the fallback is the
namespace launcher in the guest, not a container hack. (4) A stale `nvidia-caps`
node can produce `NV_ESC_RM_ALLOC`/`EBADF` on some families
(`FIELD-REPORT-gb203-5070ti.md`:147-158`); the gate does not use MIG, so this
is lower-probability but real.

## 5. GitHub runner enrollment and security

### 5.1 Identity and scope

Use a **repo-scoped** runner for `TheArchitectit/rustilio-engine`, exactly like
the existing rustilio lane (`scripts/[ci-node]-lane-runner-start.sh`:63-66). Do not
use an organization-scoped runner: a repo-scoped runner cannot pick up another
repository's jobs, which is the first containment boundary. The runner name
should identify the host, not the old [ci-node] convention: for example
`[gpu-node]-nvdriver`, with `DEVGATE_RUNNER_HOST_PREFIX=[gpu-node]` in the unit (the
proposed wrapper change in section 9).

### 5.2 Labels

The label set is:

```
self-hosted, Linux, X64, gpu-nvdriver
```

GitHub adds the first three automatically. `gpu-nvdriver` is the only custom
label. Deliberately **omit**:

- `ci-runner` — the CPU lane's label. A GPU runner that also carries it
  would receive ordinary CPU jobs, including fork-originated or untrusted ones,
  and would spend the GPU host on them (the two-tier rule, L9).
- `fleet` — the shared fleet label. It buys nothing for a single-purpose runner
  and widens the set of workflows that can target it.
- `gpu` — the generic GPU label. Within a repo-scoped runner it only matters to
  this repo's workflows, but it invites a future workflow to target "any GPU"
  and land on the nvdriver host. Use the specific label.

The label must match the workflow's `runs-on` exactly. A mismatch is the
classic "runner online forever, job queued forever" failure
(`[ci-node]-runbook.md`:207-210). The hermetic test in section 9 asserts the
label string.

### 5.3 Token minting and the credential snapshot

The fleet pattern should be reused without invention. The host holds the App
key at `/root/github-app.pem`, with `DEVGATE_APP_ID=2550930` and
`DEVGATE_APP_INSTALLATION_ID=101651861` (`[ci-node]-lane-runner-start.sh`:77-79`).
`gh-app-api --mint-only --quiet` mints an installation token; a Python
`urllib` request exchanges it for a repo registration token (lines 81-98). The
installation token stays in the environment, not in `curl`'s argv. The
registration token is exported as `RUNNER_TOKEN` and passed to podman by
**name** (`-e RUNNER_TOKEN`), never by value; the test asserts it never reaches
podman's argv (`test-[ci-node]-lane-runner.sh`:83-86, 107-110`). The runner
snapshots `.runner`/`.credentials` into
`CONFIGURED_ACTIONS_RUNNER_FILES_DIR` and runs with
`DISABLE_AUTOMATIC_DEREGISTRATION=true`, so a restart reuses the registration.
The credential and work directories are per-instance and mode `1777`; two
instances sharing one replay the base identity and the second dies with "A
session for this runner already exists" (`[ci-node]-runbook.md`:215-218`). For
the GPU lane, use a new credential path (`/var/lib/devgate/runner-config/nvdriver`)
and a new work dir (`/_work/nvdriver`); do not share [ci-node]'s NFS path.

### 5.4 Concurrency, triggers, and fork safety

- **Concurrency 1.** One runner has one worker, so two jobs cannot run at once.
  Add `concurrency: {group: cuda-nvdriver, cancel-in-progress: false}` anyway:
  it serializes a manual dispatch and the nightly run and makes the "one GPU,
  one job" policy explicit.
- **Never `cancel-in-progress: true`.** Cancelling mid-launch is a stop signal,
  not a clean rollback; a killed job can leave a context, a retained DMA buffer,
  or an unknown GPU state (`GPU_BRINGUP_GUIDE.md`:15`).
- **No `pull_request` trigger.** The repo is private, but collaborator forks
  exist (infra `github-app-api-access.md`:68-70`). A fork PR would run
  untrusted code on a host with GPU device access. Run on `workflow_dispatch`
  and `schedule`; if a push trigger is added later, restrict it to `main` and
  protect the workflow file with CODEOWNERS.
- **Least permissions.** `contents: read`; no `actions: write`, no
  `packages: write`, no secrets. `actions/checkout` sets
  `persist-credentials: false`. The workflow also refuses a public repository
  as a guard step.

### 5.5 Budget and autoscale interaction

`runner-budget.sh` discovers units matching `devgate-runner` and skips
autoscale/budget/reap units (L9). A GPU lane named
`[ci-node]-lane@nvdriver.service` or `gpu-lane@nvdriver.service` is **outside** that
set, so the CPU budget loop will never stop it mid-job. That is the desired
behavior. Do not add the lane to `runner-autoscale.sh`: a spare on a single-GPU
host would contend for the same device, and "start a spare when the queue is
waiting" is exactly wrong for concurrency 1. The simplest policy is one fixed
runner, no spares, no autoscaler, no budget enforcement. If the host is also a
general CI host (not recommended), name the GPU runner outside
`devgate-runner-*` and give it its own unit, as `[ci-node]-runner-podman` does
(`[ci-node]-runner-podman-start.sh`:1-12`; `[ci-node]-runbook.md`:306-324`).

### 5.6 Why a GPU lane must not share the normal label

If the GPU runner carries `ci-runner`, GitHub will dispatch ordinary CPU
jobs to it, because the CPU workflows use
`runs-on: [self-hosted, ci-runner]` (`ci.yml`:27, `specs.yml`:57,
`secret-validation.yml`:59, `drift-scan.yml`:29,
`guardrails-compliance.yml`:33/76/135/195/240`). Those include
`secret-validation` and `guardrails-compliance`, which run on every PR, so a
fork-originated or unreviewed PR could execute on the GPU host with device
access. The host would also be busy with CPU work and unavailable for the
acceptance run. This exact mistake happened in the GPU game fleet: a runner
holding both labels let CPU jobs siphon onto the GPU box
(`gpu-ci-fleet.md`:22-35`). The reverse is equally important: the CPU lane must
not carry `gpu-nvdriver`; a missing GPU runner should queue the job visibly,
not run it on a CPU host where it fails at the driver check
(`runner-install-runbook.md`:34-36`).

## 6. Install, migrate, and rollback runbook

**Owner-token-gated (2026-12-25):** every step in this section mutates a host —
AUTOLOAD, blacklists, initramfs rebuilds, reboots. It is sanctioned only for a
future dedicated lane host under owner decisions D-4/D-7, never for the
development workstation or build-host, and only with an explicit owner approval
token in hand. The no-install policy scan (`tests/driver_lane_policy.rs`)
covers `.github/workflows` and `scripts/`, **not** this prose; this header is
the gate for it.

This runbook is written for the dedicated host. It is deliberately explicit
about **stop conditions**, because the failure mode of a driver experiment is
often "the machine is wedged and the next step makes it worse".

### 6.1 Preconditions

The host is dedicated, headless, single-tenant, and has a recovery path: a
BMC/IPMI, a switched PDU, or a physical power button someone can reach. A host
with no out-of-band recovery is not eligible. Keep a serial console or a second
SSH session open for the whole install (`GPU_BRINGUP_GUIDE.md`:16`). Know the
card's BDF (`lspci -nnD | grep -i nvidia`) and, for a VFIO phase, its IOMMU
group. Before changing anything, verify the stock driver is healthy:
`nvidia-smi` works, a stock CUDA probe works, `dmesg` has no oops/Xid, and
`fuser -v /dev/nvidia* /dev/dri/*` prints no holders.

### 6.2 Provision the OS

Install a minimal Debian 13 or Ubuntu 24.04 x86-64 with no desktop. Install
`build-essential git curl python3 binutils kmod zstd mokutil
linux-headers-$(uname -r)` and `pahole` for a BTF kernel (`INSTALL.md`:11-18,
54-58`). Install the stock 580 userspace and verify `nvidia-smi` and a stock
CUDA probe before proceeding; record the exact package version. Decide Secure
Boot (3.4) and, if it stays on, enroll the MOK at the console now. Pin the
kernel (`apt-mark hold linux-image-... linux-headers-...`) or accept that an
upgrade is a lane outage until the module is rebuilt. Disable
`nvidia-persistenced` if present; it opens the GPU and complicates the
unload/reload path (`install.sh`:332-338`).

### 6.3 Record the stock baseline

Run the same evidence capture under the stock driver and keep it:

```
nvidia-smi -q > stock-nvidia-smi.txt
nvidia-smi -L > stock-nvidia-smi-L.txt
cargo run --locked --release --features cuda -- check-cuda 0 \
  > stock-check-cuda.log 2>&1; echo $? > stock-check-cuda.rc
```

The stock run is expected to pass; if it does not, the lane has a hardware or
userspace problem that predates nvdriver. Stop and fix the baseline first;
otherwise the nvdriver result confounds two failures.

### 6.4 Install nvdriver

1. Refresh the dedicated clone to the canonical default-branch tip with
   `python3 -B scripts/check-nvdriver.py`, build the run-start identity it
   prints, and record that SHA as run evidence; do not check out a frozen
   commit, track a branch or add a pin file (`drv-lane-07`). The run is held at
   handoff with `--expect <run-start-sha>`.
2. `make modules`; confirm the `.ko` files exist and record their SHA-256.
3. `sh tools/validate_all.sh --offline` (no module load, no GPU). The full
   `validate_all.sh` has a live `insmod` step and must not run on a shared host
   (`README.md`:103-105; `CONTRIBUTING.md`:145`).
4. `python3 tools/install_preflight.py` (read-only diagnostics:
   `INSTALL.md`:130-152`).
5. Install:

```
AUTOLOAD=1 AUTO_TUNE=0 BUILD_BRIDGES=0 \
MODPROBE_ARGS="pci_target=[BDF-0] runtime_engines=1 \
  driver_version=580.178.04 uvm_sysfs_compat=1 idle_pstate=0" \
./install.sh
```

Use the BDF and userspace version that match the host. Verify
`systemctl is-enabled nvdriver-tune.service` reports disabled (or the unit is
absent) before rebooting.

6. Rebuild the initramfs (`update-initramfs -u`). Confirm
   `nvdriver-devnodes.service` is enabled and the module is in
   `/lib/modules/$(uname -r)/updates/nvdriver`.

### 6.5 Cold boot and verify

Reboot the guest; this is the first cold boot with `nvidia_rs`, and stock must not
have touched the card in this boot. Run the 3.7 checks in order, then `nvidia-smi -L`
and the minimal CUDA probe. If `nvidia-smi` fails with "GPU access blocked", do
not reinstall; diagnose the sysfs link and device names first
(`INSTALL.md`:373-391`). Run the engine gate once, manually, before the runner
exists. If it fails, capture the evidence and stop; do not build the runner
around a failing gate. Record the boot log, module parameters
(`/sys/module/nvidia_rs/parameters/*`), hwmon readings and the exact
`driver_version`.

### 6.6 Install the runner

Build the lane image (4.7) and load it in the guest. Install the wrapper and a
unit named outside the `devgate-runner-*` namespace, for example
`gpu-lane@nvdriver.service`, with `DEVGATE_RUNNER_HOST_PREFIX=[gpu-node]`,
`DEVGATE_GPU_DEVICE_CHECK=1`, and the fleet App IDs. Start it; verify
`systemctl is-active`, `journalctl -u ...` shows "Listening for Jobs", and the
GitHub API lists `[gpu-node]-nvdriver` online with `gpu-nvdriver` and no
`ci-runner`. Run the workflow with `workflow_dispatch`; enable the
schedule only after the manual run passes.

### 6.7 Kernel upgrades and DKMS

A kernel upgrade is the most common silent lane death: the module was built for
the old `uname -r`, the new kernel has no `nvidia_rs`, and the runner starts
with no GPU.

- **Pinned kernel (recommended).** Hold the kernel and headers; upgrade
  deliberately. On upgrade: install new headers, `make modules`, reinstall with
  the same `MODPROBE_ARGS`, re-sign if Secure Boot, rebuild the initramfs,
  reboot, re-verify, run the gate. The lane is down between the upgrade and the
  re-verify; that is honest.
- **DKMS.** `dkms.conf` builds the four modules with `AUTOINSTALL="yes"`, but
  it does **not** invoke the installer's Secure Boot signing path or re-run the
  modprobe/udev/devnodes configuration. If DKMS is used, add a signing hook and
  verify the module loads after the first reboot.

In both cases the wrapper's preflight must compare the module's vermagic with
`uname -r` and refuse to start the runner on a mismatch. A runner that starts
with no GPU produces a red job for the wrong reason and wastes a queue slot.

### 6.8 MOK re-signing

If Secure Boot is on: confirm `mokutil --sb-state` says enabled; the MOK
private key must be root-readable; after every rebuild sign each installed
`.ko` with
`/lib/modules/$(uname -r)/build/scripts/sign-file sha256 <priv> <der> <ko>`
(the installer does this at `install.sh`:266-280`); reboot and confirm `dmesg`
has no "Loading of unsigned module". If the key is lost, the only recovery is a
new MOK enrollment at the physical console, which an unattended host cannot do;
that is why the key belongs in the provisioning record and why disabling Secure
Boot is legitimate for a single-tenant test host.

### 6.9 Rollback to the proprietary driver

Rollback is a first-class path. Preserve evidence off the host first.
`sudo ./uninstall.sh` unloads the modules and removes the installer's files;
`REMOVE_FIRMWARE=1` also deletes `/lib/firmware/nvidia-rs`
(`MODULE_PARAMETERS.md`:6`). The manual list is in `INSTALL.md`:520-539`:
disable `nvdriver-devnodes.service`; remove `/etc/modprobe.d/nvdriver.conf`,
`/etc/modules-load.d/nvdriver.conf`, the udev rule, the unit, the CDI drop-in
and the helper scripts; remove
`/lib/modules/$(uname -r)/updates/nvdriver`; `depmod -a`;
`systemctl daemon-reload`; rebuild the initramfs; reboot. Verify stock:
`lsmod | grep '^nvidia'`, `nvidia-smi`, and `/sys/module/nvidia/initstate`
from the stock module, not a link to `nvidia_rs`. Re-run the stock
`check-cuda`. A softer rollback is `AUTOLOAD=0`: rerun the installer in trial
mode, which removes the boot blacklist and autoload entry and lets the next
reboot bring stock back (`INSTALL.md`:331-344`).

### 6.10 Stop conditions

Stop immediately, preserve logs, and do not retry on: a kernel oops, panic or
new taint bit; an `Xid`, `Devinit DMA retained`, or `GSP-RM not confirmed
stopped` line; a `D`-state process touching `nvidia*`, or an
`nvidia-smi`/CUDA command that times out (a timeout is a stop signal,
`GPU_BRINGUP_GUIDE.md`:15`); an unload that does not return in about 15 seconds
(the 2026-12-10 livelock is the model, `GPU_BRINGUP_GUIDE.md`:18-34`); the card
missing after two cold boots or `cuInit` 999; hwmon at or above 80 C; or the
runner preflight finding a vermagic mismatch, a missing node or a non-`live`
`initstate`.

On a stop: do not reset the GPU through sysfs, do not write
`release_retained`, and do not run `reboot`/`poweroff` from automation. Capture
`dmesg`, the serial console, the module parameters and the evidence bundle; a
human decides whether a BMC power cycle is warranted (nvdriver `AGENTS.md`
section 2; `INSTALL.md`:440-475`).

## 7. Acceptance gates and evidence

### 7.1 Gate definitions

These are the **lane ladder**, `LANE-G0`–`LANE-G7`: CI acceptance gates for one
driver arm. The `LANE-` prefix keeps every label distinct from the **plan
ladder** `G0`–`G6` in [`docs/GPU-PLAN.md`](../../GPU-PLAN.md), which is an
unrelated engineering sequence; the mapping between the two ladders is recorded
in that document. A lane gate is never a plan step and vice versa.

| Gate | What it proves | Command / check | Pass condition |
|---|---|---|---|
| LANE-G0 Host preflight | the module owns the card and the userspace can see it | `lsmod`, `initstate`, `/dev` nodes, `nvidia-smi -L`, hwmon, `dmesg` | all section 3.7 checks |
| LANE-G1 Toolchain | the lane is the pinned toolchain, not a drifted image | `rustc --version`, `cargo --version`, `libnvrtc` version, `libcuda` version | rustc 1.100.1 exact; NVRTC 12.8; libcuda == driver_version |
| LANE-G2 NVRTC compile | NVRTC loads and compiles without a device | `cargo run --locked --release --features cuda -- compile-ptx` | exit 0, non-empty PTX |
| LANE-G3 NVRTC for Pascal | NVRTC compiles `compute_61` | a probe that calls NVRTC with `--gpu-architecture=compute_61` | exit 0; see the gap note below |
| LANE-G4 **The gate** | CUDA parity on the device | `cargo run --locked --release --features cuda -- check-cuda 0` | exit 0 and `^CUDA parity PASS ` |
| LANE-G5 Negative | explicit CUDA never falls back to CPU | `check-cuda 99` (invalid ordinal) and a no-libcuda run | non-zero exit, no CPU generation, the documented diagnostic |
| LANE-G6 Evidence | the result is attributable | the bundle in 7.6 | manifest hashes match; commit and module SHA recorded |
| LANE-G7 Repeatability | the result is not a one-off | three separate runs (not retries) | 3/3 LANE-G4 passes for the first acceptance |

**LANE-G3 is a gap in the current engine.** `compile-ptx` is hardcoded to
`compute_89` (`src/cuda.rs`:39-42), so it proves NVRTC loads but not that NVRTC
12.8 accepts Pascal. Two honest options: (a) add a `--arch` argument to
`compile-ptx` (a small engine change, outside this document), or (b) accept
that LANE-G4 is the first real Pascal NVRTC proof and run LANE-G2 only as a
loader check. Do not describe LANE-G2 as a Pascal compile proof. This is owner
decision D5.

### 7.2 The command and the exact pass string

```
cargo run --locked --release --features cuda -- check-cuda 0
```

Run from the checked-out repository with `--locked` so the dependency set is
pinned. The pass condition is **both** exit 0 and a stdout line matching
`^CUDA parity PASS ` (the full line is
`CUDA parity PASS (atol=0.00001, rtol=0.00001)`, `src/main.rs`:176`). Grepping only
for `PASS` can be fooled by a fixture or a log line; accepting a non-zero exit
because the line printed is also wrong. The README is explicit: only the final
line and zero exit status satisfy the gate (`README.md`:38`). No retry. A flaky
GPU is a finding; if the first acceptance is flaky, run three separate attempts
and record all three; 2/3 is red with a reproducibility problem.

### 7.3 Toolchain probe

Mirror the CPU lane's probe (`ci.yml`:36-45`) and add the CUDA facts:

```
rustc --version | grep -qx 'rustc 1.100.1 (.*)'
cargo --version
cargo clippy --version
nvidia-smi --version
nvidia-smi --query-gpu=name,driver_version,compute_cap --format=csv,noheader
```

`compute_cap` must be `6.1` for GP102/GP104. A `6.0` or `6.2` card is a
different target; record it and do not silently accept it. The `driver_version`
reported by `nvidia-smi` must equal the module's `driver_version` and the
userspace package version; a mismatch is a stop condition (the mixed-userspace
`cuInit` 803 failure, `MODULE_PARAMETERS.md`:44-46`).

### 7.4 NVRTC-only compile

`compile-ptx` is the existing no-GPU check (`README.md`:47-52`). Run it before
LANE-G4 so a loader problem is distinguished from a device problem:

```
cargo run --locked --release --features cuda -- compile-ptx > /tmp/rustilio-ptx.txt
test -s /tmp/rustilio-ptx.txt
```

It emits Ada PTX. On Pascal it proves only that NVRTC is loadable and compiles
*something*; the Pascal-specific compile happens inside LANE-G4 when `Cuda::new`
calls `compile("compute_61")`. If a true NVRTC-only Pascal gate is wanted, add
`--arch compute_61`; until then, say what the check proves (D5).

### 7.5 Negative test: no fallback

The engine's contract is that an explicit CUDA request fails rather than
silently using the CPU (`src/cuda.rs`:1; `README.md`:38`). Test it on the GPU
lane without breaking the driver:

```
set +e
cargo run --locked --release --features cuda -- check-cuda 99 > /tmp/neg.log 2>&1
rc=$?
set -e
test "$rc" -ne 0
! grep -q 'CUDA parity PASS' /tmp/neg.log
! grep -q 'generation=' /tmp/neg.log
```

An invalid ordinal exercises the device-selection error path. Add a second
negative on the **CPU lane** (no GPU, no libcuda): the same binary must exit
non-zero with "CUDA driver library is not loadable" and must not print a CPU
generation. That second test is cheap and proves the "no fallback" contract in
the lane where a missing driver is the normal state. Do not run the negative
test by unloading the GPU driver; that is a host mutation, not a test.

### 7.6 Evidence bundle

Every run uploads one artifact directory, named
`cuda-nvdriver-<run_id>-<head_sha>`, with this shape:

```
meta.json
preflight.txt
toolchain.txt
nvidia-smi-L.txt
nvidia-smi-q.xml
hwmon.tsv
lsmod.txt
modinfo.txt
module-parameters.txt
dmesg-tail.txt
rustilio-ptx.txt
check-cuda.log
check-cuda.rc
negative.log
sha256sums.txt
```

`meta.json` is the machine-readable record; it must contain at least:

```
schema_version: 1
run_id, workflow, workflow_url
repo, branch, head_sha, engine_version
host: {hostname_sha256, model, bmc_firmware, secure_boot, kernel,
       kernel_config_sha256, tainted}
gpu:  {bdf, pci_id, vbios, compute_cap, serial_sha256, uuid_sha256}
driver: {name: nvdriver, src_commit, module_sha256, module_version,
         driver_version_param, module_parameters, userspace_version,
         libcuda_sha256, nvrtc_version, nvrtc_sha256, firmware_sha256}
runner: {name, labels, image_digest, container_runtime}
result: {preflight_ok, ptx_ok, negative_ok, parity_exit_code,
         parity_pass_line, parity_pass: true|false}
timestamps: {started_utc, finished_utc}
evidence: [{path, sha256}]
```

Redact hostnames, serial numbers and GPU UUIDs (hash them) because the bundle
may be attached to an issue or a PR; the nvdriver install preflight makes the
same point about kernel release strings (`docs/INSTALL.md`:148-152`). Never put
a token, a private key or a full `dmesg` with a credential in the bundle.

`sha256sums.txt` covers every other file; the workflow recomputes it and fails
if it does not match. An evidence bundle without hashes is a story, not
evidence.

### 7.7 What the evidence does not prove

- A pass on one card does not prove another die, another VBIOS, or another
  userspace release.
- A pass does not prove performance, display, NVENC/NVDEC, suspend/resume,
  multi-GPU, or CUDA features the engine does not call.
- A pass does not prove the stock driver would pass the same gate; that is why
  the stock baseline in 6.3 is part of the evidence, not an optional extra.
- A pass does not prove the driver is safe for a desktop. The lane is a
  compute-only, headless configuration.


## 8. Workflow design

The CUDA lane is a **separate workflow**, not a job added to `ci.yml`. The CPU
hard gate stays exactly as it is: every PR and push to `main` runs
`ci.yml`, and a red CPU gate is still a real result. The CUDA workflow is an
acceptance lane that runs on demand and nightly; it does not replace, weaken or
retry the CPU gate, and it is not a required status check until it has a
stable pass record (section 11, D4).

The workflow below is the proposal. It uses only first-party actions at the
same pinned SHA the other workflows use, and it runs on the distinct label.

```yaml
# CUDA acceptance on the nvdriver lane (label gpu-nvdriver).
#
# This is NOT the PR gate. The PR gate is ci.yml on ci-runner and is
# unchanged. This workflow executes device code against a host whose kernel
# module is nvdriver's nvidia_rs.ko; it is manual + nightly, concurrency 1,
# and it never runs on pull_request (fork/untrusted code must not get a GPU).

name: CUDA nvdriver acceptance

on:
  workflow_dispatch:
  schedule:
    - cron: '17 6 * * *'   # off-round, after the drift scan

permissions:
  contents: read

concurrency:
  group: cuda-nvdriver
  cancel-in-progress: false

jobs:
  cuda-nvdriver:
    name: CUDA parity on nvdriver
    runs-on: [self-hosted, gpu-nvdriver]
    timeout-minutes: 45

    steps:
      - name: Refuse a public repository (self-hosted GPU safety)
        run: |
          test "${{ github.event.repository.private }}" = "true" || {
            echo "::error::self-hosted GPU lane refuses a public repository"; exit 1; }

      - name: Checkout
        uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262  # v4 (fleet pin)
        with:
          submodules: false
          persist-credentials: false

      - name: Host preflight (fail closed)
        run: |
          set -euo pipefail
          test -c /dev/nvidiactl
          test -c /dev/nvidia0
          test -c /dev/nvidia-uvm
          test "$(cat /sys/module/nvidia/initstate)" = "live"
          test "$(cat /sys/module/nvidia_uvm/initstate)" = "live"
          lsmod | grep -q '^nvidia_rs'
          ! lsmod | grep -qE '^nvidia(_uvm|_modeset|_drm)?\b'
          dmesg > /tmp/dmesg.txt 2>/dev/null || {
            echo "::error::cannot read dmesg; refusing a vacuous host check"; exit 1; }
          ! grep -qiE 'Oops|Xid|Devinit DMA retained|GSP-RM not confirmed' \
            /tmp/dmesg.txt || { echo "::error::host dmesg has a stop condition"; exit 1; }
          nvidia-smi -L
          nvidia-smi --query-gpu=name,driver_version,compute_cap \
            --format=csv,noheader | tee /tmp/gpu.txt
          test "$(awk -F', ' '{print $3}' /tmp/gpu.txt | head -1)" = "6.1"

      - name: Toolchain probe
        run: |
          set -euo pipefail
          rustc --version | grep -qx 'rustc 1.100.1 (.*)'
          cargo --version
          cargo clippy --version
          nvidia-smi --version
          ldconfig -p | grep -E 'libcuda\.so\.1|libnvrtc\.so\.12'

      - name: NVRTC loader/compile probe (not a Pascal proof)
        run: |
          set -euo pipefail
          cargo run --locked --release --features cuda -- compile-ptx \
            > /tmp/rustilio-ptx.txt
          test -s /tmp/rustilio-ptx.txt

      - name: CUDA parity (the gate; no retry)
        run: |
          set -o pipefail
          set +e
          cargo run --locked --release --features cuda -- check-cuda 0 \
            2>&1 | tee /tmp/check-cuda.log
          rc=${PIPESTATUS[0]}
          set -e
          echo "$rc" > /tmp/check-cuda.rc
          test "$rc" -eq 0
          grep -qE '^CUDA parity PASS ' /tmp/check-cuda.log

      - name: Negative test (explicit CUDA does not fall back)
        run: |
          set +e
          cargo run --locked --release --features cuda -- check-cuda 99 \
            > /tmp/negative.log 2>&1
          rc=$?
          set -e
          test "$rc" -ne 0
          ! grep -q 'CUDA parity PASS' /tmp/negative.log
          ! grep -q 'generation=' /tmp/negative.log

      - name: Collect evidence
        if: always()
        run: |
          set -euo pipefail
          d="evidence/${GITHUB_RUN_ID}-${GITHUB_SHA}"
          mkdir -p "$d"
          cp /tmp/check-cuda.log /tmp/check-cuda.rc /tmp/negative.log \
             /tmp/rustilio-ptx.txt /tmp/gpu.txt "$d"/ 2>/dev/null || true
          nvidia-smi -q > "$d/nvidia-smi-q.xml" 2>&1 || true
          nvidia-smi -L > "$d/nvidia-smi-L.txt" 2>&1 || true
          lsmod > "$d/lsmod.txt"
          modinfo nvidia_rs > "$d/modinfo.txt" 2>&1 || true
          cat /sys/module/nvidia_rs/parameters/* > "$d/module-parameters.txt" \
            2>&1 || true
          dmesg | tail -n 500 > "$d/dmesg-tail.txt" 2>&1 || true
          uname -a > "$d/uname.txt"
          { uname -a; rustc --version; nvidia-smi --version; } > "$d/toolchain.txt"
          cp /tmp/gpu.txt "$d/preflight.txt" 2>/dev/null || true
          gpu_query="temperature.gpu,clocks.current.graphics,clocks.current.memory,utilization.gpu"
          nvidia-smi --query-gpu="$gpu_query" --format=csv > "$d/hwmon.tsv" 2>&1 || true
          (cd "$d" && sha256sum * > sha256sums.txt)

      - name: Write meta.json
        if: always()
        run: |
          d="evidence/${GITHUB_RUN_ID}-${GITHUB_SHA}"
          mkdir -p "$d"
          ko="/lib/modules/$(uname -r)/updates/nvdriver/nvidia_rs.ko"
          jq -n \
            --arg run_id "$GITHUB_RUN_ID" \
            --arg workflow "$GITHUB_WORKFLOW" \
            --arg url "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID" \
            --arg branch "$GITHUB_REF_NAME" \
            --arg sha "$GITHUB_SHA" \
            --arg kernel "$(uname -r)" \
            --arg secure_boot "$(mokutil --sb-state 2>/dev/null || echo unknown)" \
            --arg module_sha "$(sha256sum "$ko" 2>/dev/null | awk '{print $1}')" \
            --arg driver_version "$(cat /sys/module/nvidia_rs/parameters/driver_version 2>/dev/null || true)" \
            --arg nvrtc "$(ldconfig -p | awk '/libnvrtc.so.12/{print $NF; exit}')" \
            --arg gpu "$(cat /tmp/gpu.txt 2>/dev/null || true)" \
            --arg parity_rc "$(cat /tmp/check-cuda.rc 2>/dev/null || echo missing)" \
            --arg parity_line "$(grep -E '^CUDA parity PASS ' /tmp/check-cuda.log 2>/dev/null || true)" \
            '{schema_version:1, run_id:$run_id, workflow:$workflow, workflow_url:$url,
              branch:$branch, head_sha:$sha,
              host:{kernel:$kernel, secure_boot:$secure_boot}, gpu:$gpu,
              driver:{name:"nvdriver", module_sha256:$module_sha,
                      driver_version_param:$driver_version, nvrtc:$nvrtc},
              result:{parity_exit_code:$parity_rc, parity_pass_line:$parity_line}}' \
            > "$d/meta.json"

      - name: Upload evidence
        if: always()
        uses: actions/upload-artifact@v4  # pin to a SHA before enabling (fleet rule)
        with:
          name: cuda-nvdriver-${{ github.run_id }}-${{ github.sha }}
          path: evidence/
          retention-days: 30
```

Four design notes:

- **`timeout-minutes: 45`** is generous for a gate that should finish in a few
  minutes. It bounds a wedged `cuInit`/launch without turning a slow first
  build into a failure. A timeout is a stop signal; the next run must start
  with the preflight, not with a retry of the same job.
- **`if: always()` on evidence** means a failed gate still uploads the log that
  explains it. A red run with no evidence is not useful.
- **The negative test is in the same job** because it needs the same binary and
  the same image. The stricter missing-library negative belongs on the CPU
  lane, where the absence is real.
- **The workflow does not run `check-local.sh`.** That is the CPU gate's job.
  Duplicating it here would make the GPU lane slow and would hide which gate
  failed. If the owner wants a build sanity check, the checkout plus
  `cargo build --locked --release --features cuda` is enough, and LANE-G4 does it
  implicitly.

Relationship to the hard gate: the existing `ci.yml` remains the required
check on every PR and push. The CUDA workflow's result is reported separately;
a red CUDA run does not block a CPU-only change, but it does block any claim
that "CUDA works on nvdriver". After three consecutive green nightly runs on
`main`, the owner may add the workflow as a required check for `main` only
(not for PRs, where a GPU outage would block unrelated work). Until then it is
advisory-with-teeth: its failures are triaged, not ignored.

## 9. Infra-info patch proposal (not applied)

**Read this first.** `[ci-node]` is a diskless CPU node with no GPU (L3). The
patch below is written for a **GPU host or a GPU VM**, using the existing
`[ci-node]-lane-runner-start.sh` wrapper as deployment glue because it already
implements the fleet's token, credential and payload contract. Applying it to
[ci-node] would fail closed at the device check (exit 6) and would start a
restart loop; do not do that. On [ci-node], only the inventory guard is relevant,
and it is disabled by default.

The patch is text for review. It was not applied, and no file in
the infra-info checkout was modified. The canonical, validator-checked
patch is kept untracked in the local `infra-info/` drop at `ops/ci/nvdriver-lane/infra-info.patch` (D-REV-1); it passes
`git apply --check` against the checkout and its patched wrapper passes
`scripts/test-[ci-node]-lane-runner.sh`. The hunks below are illustrative and their
line numbers drift with the target branch.

### 9.1 `scripts/[ci-node]-lane-runner-start.sh`

Add the lane case after `rustilio`, add a host-prefix override so a GPU host
does not call itself `[ci-node]`, and add the device block at the bottom. Line
numbers are approximate; the context is exact.

```diff
--- a/scripts/[ci-node]-lane-runner-start.sh
+++ b/scripts/[ci-node]-lane-runner-start.sh
@@ -63,6 +63,11 @@ case "$LANE" in
   rustilio)
     REPO=TheArchitectit/rustilio-engine
     LABELS=ci-runner,fleet
     IMAGE=localhost/devgate-runner-rustilio:local ;;
+  nvdriver)
+    # GPU lane: one runner, one card, no CPU label. See
+    # docs/research/alternate-driver-support/04-ci-runner-infra.md.
+    REPO=TheArchitectit/rustilio-engine
+    LABELS=gpu-nvdriver
+    IMAGE=localhost/devgate-runner-nvdriver:local ;;
   *)
     echo "unknown [ci-node] lane '$LANE'" >&2
     exit 2 ;;
@@ -102,7 +107,10 @@ export RUNNER_TOKEN="$RT"
 
-NAME="[ci-node]-${LANE}"
+# The default keeps every existing [ci-node] runner name stable. A GPU host sets
+# DEVGATE_RUNNER_HOST_PREFIX=[gpu-node] so the name identifies the real host.
+NAME="${DEVGATE_RUNNER_HOST_PREFIX:-[ci-node]}-${LANE}"
 [ -n "$REPLICA" ] && NAME="${NAME}-r${REPLICA}"
@@ -171,6 +179,27 @@ case "$LANE" in
       -e CONTAINER_HOST=unix:///var/run/docker.sock \
       -e DOCKER_HOST=unix:///var/run/docker.sock \
       -e XDG_RUNTIME_DIR=/home/runner ;;
+  nvdriver)
+    # The kernel module belongs to the host; the container only consumes the
+    # three stock-named nodes and the /dev/char lookups libcuda needs. The
+    # device check fails closed so a runner never starts on a host whose
+    # nvdriver module or devnodes unit is missing.
+    GPU_DEV_ROOT="${DEVGATE_GPU_DEVICE_ROOT:-/dev}"
+    if [ "${DEVGATE_GPU_DEVICE_CHECK:-1}" = "1" ]; then
+      for n in nvidiactl nvidia0 nvidia-uvm; do
+        [ -c "${GPU_DEV_ROOT}/${n}" ] || {
+          echo "nvdriver lane requires ${GPU_DEV_ROOT}/${n}; is nvidia_rs loaded and nvdriver-devnodes active?" >&2
+          exit 6
+        }
+      done
+    fi
+    set -- "$@" \
+      --device "${GPU_DEV_ROOT}/nvidiactl:/dev/nvidiactl" \
+      --device "${GPU_DEV_ROOT}/nvidia0:/dev/nvidia0" \
+      --device "${GPU_DEV_ROOT}/nvidia-uvm:/dev/nvidia-uvm" \
+      -v /dev/char:/dev/char:ro
+    ;;
 esac
```

Why these choices:

- The device check is before the `podman run`, so a missing GPU is a clear
  error (exit 6), not a container that starts and fails a job later.
- `DEVGATE_GPU_DEVICE_ROOT` is a test seam; the hermetic test cannot create
  real character devices without root.
- `DEVGATE_GPU_DEVICE_CHECK=0` is for the hermetic test only. A production
  unit must leave it at `1`.
- `-v /dev/char:/dev/char:ro` is the libcuda node-lookup contract (Sec.4.2). It
  is a read-only view; the container cannot create nodes.
- The lane gets no podman socket and no extra capabilities.

### 9.2 `scripts/install-[ci-node]-lanes.sh`

Add a GPU inventory entry that is **guarded**, so the [ci-node] inventory is
unchanged unless the host explicitly opts in:

```diff
--- a/scripts/install-[ci-node]-lanes.sh
+++ b/scripts/install-[ci-node]-lanes.sh
@@ -22,6 +22,10 @@ LANES=(
   "radvulscanner:1"
   "rustilio:1"
 )
+
+# GPU lanes are inventory only on a host that has the nvdriver nodes. [ci-node]
+# has no GPU; DEVGATE_GPU_HOST=1 on the GPU host adds this entry. The guard
+# keeps a [ci-node] reimage from starting a lane that must fail closed.
+GPU_LANES=("nvdriver:1")
 
 [ "$(id -u)" -eq 0 ] || { echo "run as root on [ci-node]" >&2; exit 2; }
@@ -31,6 +35,9 @@ LANES=(
   || { echo "unit missing: /etc/systemd/system/[ci-node]-lane@.service" >&2; exit 4; }
 
+if [ "${DEVGATE_GPU_HOST:-0}" = "1" ]; then
+  LANES+=("${GPU_LANES[@]}")
+fi
+
 systemctl daemon-reload
 for entry in "${LANES[@]}"; do
```

The same guard should appear in the GPU host's provisioning script, or the GPU
host can simply run `DEVGATE_GPU_HOST=1 bash install-[ci-node]-lanes.sh`. The
authoritative inventory stays one file, which is the point of the existing
script (`install-[ci-node]-lanes.sh`:9-10`).

### 9.3 `scripts/test-[ci-node]-lane-runner.sh`

Add the lane assertions after the rustilio block (around line 151):

```diff
--- a/scripts/test-[ci-node]-lane-runner.sh
+++ b/scripts/test-[ci-node]-lane-runner.sh
@@ -149,6 +149,41 @@ run_lane rustilio
 ! grep -q -- '/run/podman/podman.sock' "$FAKE_PODMAN_LOG" \
   || fail "rustilio: podman socket leaked into a lane that does not need it"
 echo 'PASS rustilio carries the Rust gate label without a podman socket'
 
+export DEVGATE_GPU_DEVICE_CHECK=0
+run_lane nvdriver
+unset DEVGATE_GPU_DEVICE_CHECK
+grep -q -- '--name [ci-node]-runner-nvdriver ' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: wrong container name"
+grep -q -- 'RUNNER_NAME=[ci-node]-nvdriver' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: wrong runner name"
+grep -q -- 'RUNNER_LABELS=gpu-nvdriver' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: labels do not match the workflow's runs-on"
+! grep -q -- 'RUNNER_LABELS=.*ci-runner' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: GPU lane must not carry the CPU label"
+grep -q -- 'localhost/devgate-runner-nvdriver:local' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: wrong lane image"
+grep -q -- 'REPO_URL=https://github.com/TheArchitectit/rustilio-engine' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: wrong repository"
+grep -q -- '--device .*/nvidiactl:/dev/nvidiactl' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: /dev/nvidiactl was not passed"
+grep -q -- '--device .*/nvidia0:/dev/nvidia0' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: /dev/nvidia0 was not passed"
+grep -q -- '--device .*/nvidia-uvm:/dev/nvidia-uvm' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: /dev/nvidia-uvm was not passed"
+grep -q -- '-v /dev/char:/dev/char:ro' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: /dev/char lookup path is missing"
+! grep -q -- '/run/podman/podman.sock' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: podman socket leaked into the GPU lane"
+echo 'PASS nvdriver carries only the GPU label and the three device nodes'
+
+# The device check must fail closed before podman runs. The fake root has no
+# character devices, so the wrapper must exit 6 and never call podman.
+: > "$FAKE_PODMAN_LOG"
+set +e
+DEVGATE_MINT_HELPER="$WORK/bin/gh-app-api" \
+DEVGATE_[ci-node]_WORK_ROOT="$WORK/work" \
+DEVGATE_[ci-node]_CONFIG_ROOT="$WORK/config" \
+DEVGATE_GPU_DEVICE_ROOT="$WORK/no-devices" \
+DEVGATE_GPU_DEVICE_CHECK=1 \
+  bash "$SCRIPT" nvdriver >/dev/null 2>&1
+rc=$?
+set -e
+[ "$rc" -eq 6 ] || fail "nvdriver: missing devices must exit 6, got $rc"
+! grep -q -- '--device' "$FAKE_PODMAN_LOG" \
+  || fail "nvdriver: podman run started despite missing devices"
+echo 'PASS nvdriver fails closed when the GPU nodes are absent'
```

The success-path test exports `DEVGATE_GPU_DEVICE_CHECK=0` for this lane
because the fake environment has no real `/dev/nvidia*`. The
fail-closed test uses the default `1` and an empty root. Both paths are
hermetic; neither needs root, network or a GPU, matching the existing test's
design (`test-[ci-node]-lane-runner.sh`:1-8`).

### 9.4 `ci-fleet/[ci-node]-runbook.md` (new section)

Insert after the "Second-host lane runners" section:

```markdown
## GPU lane: rustilio CUDA acceptance (nvdriver)

`[ci-node]` has no GPU. This lane runs on a **dedicated GPU host** (or a
disposable VFIO VM) and is registered here only so the wrapper, inventory and
tests stay one design. On [ci-node] the inventory guard keeps it off.

| | |
|---|---|
| Host | `[gpu-node]` (dedicated, headless, single tenant) |
| Runner | `[gpu-node]-nvdriver` |
| Labels | `gpu-nvdriver` only (never `ci-runner`, never `gpu`) |
| Image | `localhost/devgate-runner-nvdriver:local` |
| Work dir | `/_work/nvdriver` |
| Credentials | `/var/lib/devgate/runner-config/nvdriver` |
| Inventory | `nvdriver:1`, gated by `DEVGATE_GPU_HOST=1` |
| Unit | `[ci-node]-lane@nvdriver.service` with `DEVGATE_RUNNER_HOST_PREFIX=[gpu-node]` |

Prerequisites on the GPU host: `nvidia_rs` loaded from cold boot with
`runtime_engines=1`, `pci_target=<bdf>`, `driver_version=<installed 580>`,
`uvm_sysfs_compat=1`; `/dev/nvidia{ctl,0,-uvm}` present; `cat
/sys/module/nvidia/initstate` and `/sys/module/nvidia_uvm/initstate` both
`live`; the stock 580 userspace and NVRTC 12.8 in the image; no stock nvidia
modules loaded. The wrapper fails closed (exit 6) if the nodes are missing.

Do not enroll this lane on [ci-node], do not add it to the lane autoscaler, and do
not give it the podman socket. The CUDA workflow is manual + nightly,
concurrency 1, and never runs on `pull_request`. Rollback is `./uninstall.sh`
plus an initramfs rebuild; the full runbook is
`rustilio-engine/docs/research/alternate-driver-support/04-ci-runner-infra.md`.
```

The runbook is the operational summary; the engine document is the long form.
Keeping both is deliberate: the infra repository is where an operator looks
first, and the engine repository is where the acceptance criteria live.

## 10. Risk register

Likelihood and impact are judgments, not measurements. "Signal" is what the
lane should watch; "owner" is the role that decides, not a person.

| Risk | Likelihood | Impact | Signal | Mitigation | Owner |
|---|---|---|---|---|---|
| GPU hang or reset during bring-up | Medium | High | `nvidia-smi` timeout, Xid, D-state process | dedicated host; short timeouts; stop on first hang; no retry | infra |
| Host kernel oops/panic | Medium | High | taint, `dmesg` oops, console | dedicated host; `panic_on_oops` policy decided; BMC recovery | infra |
| Module unload livelock | Low | High | `rmmod` not returning in ~15 s | never unload while a holder exists; power-cycle decision by a human | infra |
| Auto-tune panic/reset | Medium | High | `nvdriver-tune` running, GPU reset | `AUTO_TUNE=0`, verify unit disabled | infra |
| Secure Boot unsigned module | Medium | Medium | module load refused at boot | disable SB or enroll MOK; re-sign every rebuild | infra |
| Firmware drift (wrong release) | Medium | High | `gp10x.fw` missing/wrong; bring-up fails | extract from 580.178.04 object; hash the file; record it | infra |
| Userspace/module version mismatch | High | Medium | `cuInit` 803/999; `nvidia-smi` version differs | one userspace version; `driver_version` equal; preflight | engine/infra |
| NVRTC 12.8 refuses Pascal | Medium | High | `compute_61` compile error | early LANE-G3 probe; fallback is an engine/toolkit decision | engine |
| Cold-POST refusal (GP102 / GP104-exception) | High | High | card absent after cold boot | use GTX 1070/P4; GP102 only manual/warm | owner |
| Shared-host contamination | High on shared | High | other jobs' OOM, clocks, VRAM | never the personal host; dedicated only | owner |
| Secret exposure | Low | High | token/key in argv or logs | App mint on host, token by name, no secrets in jobs, no fork triggers | infra |
| Budget/autoscaler stops the runner | Low | Medium | unit stopped mid-queue | name outside `devgate-runner-*`; no autoscaler | infra |

The two risks that dominate the design are **cold-POST refusal** and **shared
host contamination**. Both are avoided by the host choice, not by a software
workaround. The software risks (NVRTC, userspace mismatch, module load) are
detectable by the preflight or the gate, which is why the preflight is a gate
and not a log line.

## 11. Owner decisions

| # | Decision | Options | Recommendation | Why |
|---|---|---|---|---|
| D1 | Host shape | VFIO guest on a dedicated host / bare metal / shared dev host | VFIO guest on a dedicated host, one assigned card, in every phase | bare metal and shared/dev hosts are out of envelope; only the VFIO guest is unattended and recoverable |
| D2 | Acceptance target | GP104 (GTX 1070/P4) / GP102 (the GP102 cell/P40) / Turing T4 | GP104 for the lane; GP102 manual | cold-POST text excludes GP102 / GP104-exception; GTX 1070/P4 are named verified |
| D3 | Secure Boot | disabled / MOK-enrolled | disabled on a single-tenant test host, or MOK if policy requires | an unattended host cannot complete MokManager |
| D4 | CUDA lane status | advisory/nightly / required on main / required on PRs | advisory/nightly now; required on main after 3 green runs | hardware availability must not block unrelated PRs |
| D5 | Pascal NVRTC-only gate | add `compile-ptx --arch` / rely on LANE-G4 | add `--arch` (small engine change) | LANE-G2 currently proves only Ada |
| D6 | Kernel policy | pinned / DKMS | pinned + explicit rebuild | DKMS does not sign or reconfigure the devnodes unit |
| D7 | Recovery authority | human power-cycle / automation via BMC | human decides; automation alerts only | nvdriver's safety rules forbid agent reboots |
| D8 | Whether to run the gate in a container at all | container / host | container with manual `--device`; no host-level fallback | isolation and reproducibility; a host-level fallback is outside the envelope and stays research only |

D2 is the decision that most affects cost. If the owner insists on GP102
coverage in CI, the first step is a cold-boot test on the GP102 cell, not a
purchase; the result decides whether a GP102 lane is even possible on the
current tree.

## 12. Falsifiable experiment

### 12.1 Hypothesis

**H1.** In a disposable VFIO guest with exactly one assigned GP104 (GTX 1070 or
Tesla P4) on approved dedicated hardware, with nvdriver built from the run-start
identity that `scripts/check-nvdriver.py` prints (the write-up was derived at
historical `1980a84`; that SHA is history, not a pin, and the run-start SHA is
recorded as run evidence), `runtime_engines=1`, `driver_version` equal to the
installed 580 userspace, and NVRTC 12.8, the engine command

```
cargo run --locked --release --features cuda -- check-cuda 0
```

exits 0 and prints `CUDA parity PASS` on three consecutive guest cold boots, with
no CPU fallback and no host stop condition.

**H2 (container equivalence).** The same command in the lane container, with
the three device nodes and `/dev/char` mapped, produces the same verdict as the
guest-level command on the same boot.

**H3 (upgrade survival).** After a documented kernel upgrade and module
rebuild (same `MODPROBE_ARGS`, re-signed if Secure Boot), the lane returns to
H1's result without a manual GPU reset.

**H4 (safety).** A job killed at the CUDA step (SIGTERM/timeout) leaves the guest
recreatable and the dedicated host usable: the next preflight passes and the next
gate run passes.

### 12.2 Procedure

1. Provision the guest on the dedicated host; record the stock baseline (6.3).
2. Install nvdriver in the guest (6.4) and cold-boot the guest (6.5).
3. Run the guest-level gate three times, with a guest cold boot between runs (or
   a full module unload/reload; record which).
4. Build the container image and run the same gate three times; compare
   guest-level and container.
5. Upgrade the guest kernel, rebuild, reboot the guest, repeat step 3 once; then
   kill a run at the CUDA step and re-run the preflight and gate.

### 12.3 Predictions and refutations

| Prediction | Refuted if |
|---|---|
| 3/3 guest runs PASS | any run exits non-zero or lacks the PASS line |
| `compute_cap` is 6.1 | it reports another capability |
| `nvidia-smi` shows the card from cold boot | the card is absent after a cold boot (cold-POST refusal) |
| `cuInit` succeeds | error 999 or "GPU access blocked" |
| NVRTC compiles `compute_61` | NVRTC rejects the architecture |
| the container matches the host | container fails while host passes |
| the lane survives a kernel upgrade | module vermagic mismatch or gate fails after rebuild |
| a killed job leaves the host usable | next preflight or gate fails |
| no CPU fallback | `check-cuda 99` prints a CPU generation or exits 0 |

The experiment cannot show: performance, display, NVENC/NVDEC, suspend/resume,
multi-GPU, other Pascal dies, other userspace releases, or long-run stability.
Those are separate experiments and separate claims.

## 13. Open questions and unverified claims

1. **Does a GP102 cell cold-boot under `1980a84`?** The parameter text
   refuses GP102 in the cold-POST opt-in; whether the ordinary geometry probe
   works is unverified. This is the first manual experiment.
2. **Does NVRTC 12.8 compile `compute_61`?** CUDA 12.8 deprecates offline
   compilation for Maxwell/Pascal/Volta (and CUDA 13 removes it, inferred from
   NVIDIA's release policy, not from a file here). The lane must prove it.
3. **Does a bind-mounted `/dev/nvidia*` survive podman `--device`?** Expected,
   unverified on the target host; the fallback is `compat_chardev_major=1` or
   host-level execution.
4. **Which 580 userspace will the chosen distro provide?** 580.178.04 is the
   baseline; 580.196.11 is the development host's installed version. Record the
   exact package and hashes before the first run.

## 14. Sources read

Engine (commit `7e0de4e`): `docs/ci.md`; `ops/ci/runner/Containerfile`;
`.github/workflows/ci.yml`, `drift-scan.yml`, `guardrails-compliance.yml`,
`secret-validation.yml`, `specs.yml`; `scripts/check-local.sh`; `README.md`
(CUDA acceptance); `.devgate/AGENTS.md`; `Cargo.toml`; `src/cuda.rs`;
`src/main.rs`; `docs/research/alternate-driver-support/03-engine-integration-design.md`
(for consistency; not duplicated).

Infra-info (commit `325374f`, read-only): `ci-fleet/[ci-node]-runbook.md`;
`ci-fleet/gpu-ci-fleet.md`; `ci-fleet/2026-12-12-biteclub-gpu-reregistration.md`;
`ci-fleet/runner-install-runbook.md`; `ci-fleet/github-app-api-access.md`;
`scripts/[ci-node]-lane-runner-start.sh`; `scripts/install-[ci-node]-lanes.sh`;
`scripts/test-[ci-node]-lane-runner.sh`; `scripts/[ci-node]-runner-podman-start.sh`;
`scripts/[ci-node]-runner-heartbeat.sh`; `scripts/runner-budget.sh`;
`scripts/runner-budget-watch.sh`; `scripts/runner-autoscale.sh`;
`scripts/systemd/[ci-node]-lane@.service`.

nvdriver (commit `1980a84`): `README.md`; `docs/INSTALL.md`;
`docs/GPU_BRINGUP_GUIDE.md`; `docs/MODULE_PARAMETERS.md`; `docs/AUTO_TUNE.md`;
`docs/GPU_SUPPORT_MATRIX.md`; `CONTRIBUTING.md`; `AGENTS.md`;
`docs/FIELD-REPORT-gtx-1080-gp104.md`;
`docs/FIELD-REPORT-tesla-p40-dual-gp102.md`;
`docs/FIELD-REPORT-gb203-5070ti.md`; `docs/cmp50hx-bar1-64m-confirm-v1-2026-12-22-1032.md`;
`kernel-open/nvidia/rmapi_node.c`; `kernel-open/nvidia/uvm_node.c`;
`install.sh`; `dkms.conf`; `rust-toolchain.toml`; `tools/bind_dev_nodes.sh`;
`tools/rmapi_namespace_launcher.py`; `HANDOFF.md`:835-850.

No file in either repository was modified except this document. No GPU,
driver, kernel module, package or container state was touched.
