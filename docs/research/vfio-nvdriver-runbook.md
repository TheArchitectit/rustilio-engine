# build-host VFIO passthrough runbook — IOMMU group, guest, rollback

**Date:** 2026-12-24
**Item:** queue 28 — "build-host VFIO passthrough runbook: IOMMU group, guest,
rollback".
**Output:** this document. **Gate:** commands inspect-only.
**Scope:** documentation only. No driver was built, installed, loaded or unloaded;
no module was loaded; no service was started, stopped or restarted; no device was
opened; no `nvidia-smi`, CUDA or PCI bind/unbind ran; nothing was rebooted.
**Reference trees:** `rustilio-engine` at `work/queue-wave2`; the pinned nvdriver
checkout `/tmp/nvdriver-src` (`1980a84`, the same pin item 27 audited).

Command labels used throughout:

- **[I]** inspect-only — reads files, `/proc`, `/sys` or PCI config; opens no
  NVIDIA device, writes nothing, loads nothing. This is the set the item's gate
  covers, and the only set an automated run may execute.
- **[D]** device-read — read-only in effect but it opens `/dev/nvidia*`, so it is
  device work and belongs to the owner window (item 27 applied the same rule to
  `nvidia-smi`).
- **[OWNER]** mutating or privileged — bind/unbind, module load, service stop,
  QEMU launch, reboot. Owner-scheduled window only, never automation.

Evidence labels: **[I]** inspected in a repository document or the pinned tree at
the cited path; **[U]** unverified — the text says what would settle it. There
are no **[M]** rows: this run measured nothing on build-host.

---

## 1. Bottom line

1. **This runbook does not reopen build-host as a CI host, and nothing here
   contradicts that decision.** `docs/research/alternate-driver-support/04-ci-runner-infra.md`
   records it as L12 ("`build-host` is not a CI host; its GPU runner was
   deregistered", citing infra `2026-12-12-biteclub-gpu-reregistration.md`:100-112)
   and §2 rejects the host for the lane. What follows is the bounded procedure
   for **one manual, owner-scheduled VFIO window** on that machine — the only Ada
   silicon the fleet has — and nothing else.
2. **The first gate is not IOMMU; it is the card's other user.** Binding the
   4080 SUPER to `vfio-pci` removes it from the host kernel. The daily driver
   `strata-qwen4-unc-ad-q4km.service` holds ~15.7 GB of the card's 16 GB
   (`docs/qa/2026-12-24-cuda-device-parity-build-host.md`:12-13), so the window is a
   model-service outage measured in the guest's run time plus a reload. A
   runbook that starts at `lspci` and forgets this is wrong.
3. **Rollback is a reboot, not sysfs gymnastics.** nvdriver's runner never
   rebinds a device it unbound
   (`/tmp/nvdriver-src/docs/GPU_BRINGUP_GUIDE.md`:127) and nvdriver's own agent
   rules forbid returning a card to stock `nvidia.ko` after `vfio-pci` has
   touched it unless that is explicitly required and verified clean
   (`/tmp/nvdriver-src/AGENTS.md`, §1 step 7). A reboot clears
   `driver_override`, re-probes the card with the stock driver and restarts the
   model unit. That is the primary path; the manual rebind is the exception.
4. **Nothing was executed against build-host in this run.** The host resolves
   (`192.0.2.10   host.example.invalid`) but `ssh` timed out during
   banner exchange on port 22 from the development host, so every Phase A cell is
   **[U]** and is listed as a command for the owner to run, not as a value.
5. **The two Ada gaps item 27 left open are exactly what this window would
   close** — `CU_DEVICE_ATTRIBUTE_MEMORY_POOLS_SUPPORTED` (115) and primary
   context on AD10x (`docs/research/nvdriver-ada.md` §8). Neither is closed by
   the current `check-cuda`, which prints no attribute. See §6.3: the probe is a
   prerequisite, not a footnote.

---

## 2. What the run is for

| Question | Where it stands |
| --- | --- |
| Does `check-cuda` pass on Ada under `nvidia_rs`? | No result anywhere. build-host's green run is under the proprietary 580.196.07 (`docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md`:26-31) |
| Is attribute 115 available on AD10x under nvdriver? | Unanswered; no source in the pin settles it (`docs/research/nvdriver-ada.md` §6-§7) [I] |
| Does `cuDevicePrimaryCtxRetain` work on AD10x? | Unanswered. The cleanest GB20x transcript proves `cuCtxCreate_v2` only (`docs/research/nvdriver-ada.md`, findings 2) [I] |
| Which NVRTC generation does an Ada nvdriver module accept? | Unanswered. 12.4 passes under 580.196.07; the nvdriver cell is open (`docs/research/nvdriver-ada.md` §7, engine NVRTC floor) [I] |

The run is worth one window because it converts four "unanswered" cells into
measured ones on real Ada silicon, and because a guest panic or hang costs a VM
restart instead of a host recovery — the argument
`04-ci-runner-infra.md`:247-253 makes for the VFIO shape [I].

**Owner precondition (not negotiable):** re-affirm the window for this specific
use. L12 is a recorded owner decision; a runbook cannot silently overrule it.

---

## 3. Phase A — inspect-only preflight

Run as the normal `build-host` account. `sudo` appears only for `dmesg`, because
`kernel.dmesg_restrict` may be set; that call reads the ring buffer and writes
nothing. Substitute the real BDF from A-1 everywhere `<BDF>` appears.

### A-1 — silicon, slot, current driver

<!-- inspect-only -->
```sh
$ lspci -nnD | grep -iE 'nvidia|vga|3d|display'
$ lspci -vv -s 0000:<BDF>
$ readlink -f /sys/bus/pci/devices/0000:<BDF>/driver
$ cat /sys/bus/pci/devices/0000:<BDF>/revision
```

- A-1a names the GPU and its sibling functions, and whether the platform has a
  second display adapter (the console path that survives the bind).
- A-1b supplies the `Region` lines (BAR1/ReBAR) and `ACSCtl` from PCI config.
  Unprivileged `lspci -vv` shows a reduced capability set; the BAR sizes are the
  part that matters here.
- A-1c must print a path ending in `/drivers/nvidia` before any bind. If it is
  already `vfio-pci`, a previous run did not roll back — stop and go to §7 D-1.
- A-1d is context only: Ada boards in this fleet were not revision-checked in any
  document in this repo [U].

### A-2 — IOMMU state and group membership

<!-- inspect-only -->
```sh
$ cat /proc/cmdline
$ sudo dmesg | grep -iE 'DMAR|AMD-Vi|IOMMU'
$ ls /sys/kernel/iommu_groups/
$ readlink -f /sys/bus/pci/devices/0000:<BDF>/iommu_group
$ ls -la /sys/bus/pci/devices/0000:<BDF>/iommu_group/devices/
$ cat /sys/bus/pci/devices/0000:<BDF>/iommu_group/type
```

| Check | Pass | Stop if |
| --- | --- | --- |
| `/proc/cmdline` has `intel_iommu=on` or `amd_iommu=on` (add `iommu=pt` for the pinned-identity shape) | present | absent — the group does not exist and enabling it is a boot change, not a preflight |
| `dmesg` shows DMAR/AMD-Vi initialised without faults | clean lines | `DMAR: [FAULT]`, `AMD-Vi: Event logged` |
| group members | only functions on `domain:bus:slot` of `<BDF>` | any member on a **different slot** — the runner refuses that group (`GPU_BRINGUP_GUIDE.md`:111) [I] |
| `iommu_group/type` | `DMA` | `identity` — no translation, passthrough would be unsafe |

nvdia's guide states the rule the runner enforces: single-device server-card
groups are accepted, and consumer multi-function groups are accepted **provided
every member sits on the same slot** — the `.0` GPU plus `.1` HDA audio, and on
some boards `.2` USB-C and `.3` UCSI (`GPU_BRINGUP_GUIDE.md`:105-111) [I]. An
Ada consumer card in a desktop slot is normally the multi-function case, so A-2e
is the row that decides the run.

### A-3 — holders, console path, runners present

<!-- inspect-only -->
```sh
$ lsmod | grep -E '^(nvidia|vfio|kvm)'
$ cat /sys/module/nvidia/initstate
$ ls -l /dev/nvidia* /dev/dri/ 2>&1
$ fuser -v /dev/nvidia* /dev/dri/* 2>&1
$ systemctl is-active strata-qwen4-unc-ad-q4km.service
$ lscpu | grep -iE 'Vendor ID|Model name|Hypervisor'
$ ls -l /dev/kvm
$ mokutil --sb-state
```

- `initstate` must read `live` for the stock module; anything else is a
  pre-existing fault (`04-ci-runner-infra.md` §6.1, §6.10) [I].
- `fuser` names the model server's fds on `/dev/nvidia*`. A holder at preflight
  time is expected and is not a failure; a holder **during** the window is the
  stop condition.
- `/dev/kvm` present means the KVM modules are already loaded; absence means the
  window also needs a module load, which is a `[OWNER]` act.
- `mokutil --sb-state` decides whether the **guest** can load `nvidia_rs.ko`
  unsigned. The host side of VFIO binds `vfio-pci`, which needs no signature.
- CPU vendor (A-3f) selects `intel_iommu=on` vs `amd_iommu=on` in A-2.

### A-4 — runner self-check (touches no GPU or sysfs)

<!-- inspect-only -->
```sh
$ python3 /tmp/nvdriver-src/tools/vm/run_vfio_guest.py --self-check
```

The runner documents this as "the offline unit test suite (touches no GPU or
sysfs)" (`tools/vm/run_vfio_guest.py`:12) [I] and it needs no root
(`GPU_BRINGUP_GUIDE.md`:127) [I]. It validates the runner's own invariants on the
target host before the window, which is the cheapest failure to fix.

---

## 4. Phase A record

The owner fills this with A-1..A-4 output; it is the document that makes the
window auditable. Empty cells are the point — they are what is still unknown.

| Cell | Value | Source |
| --- | --- | --- |
| GPU BDF | | A-1a |
| GPU PCI id | | A-1a |
| Audio BDF | | A-1a |
| Other group members | | A-2e |
| IOMMU group number | | A-2d |
| `iommu_group/type` | | A-2f |
| IOMMU kernel args | | A-2a |
| CPU vendor | | A-3f |
| Second display adapter (iGPU/other) | | A-1a |
| Serial/BMC console available | | owner |
| Secure Boot state | | A-3h |
| Stock driver version | | A-3b, `nvidia-smi` in window |
| Stock `check-cuda` rc + log | | window step W-1 |
| Model unit name / state | | A-3e |
| VRAM held before stop | | window step W-2 |

**Gate to enter Phase B:** IOMMU on, group single-slot, type `DMA`, a console
path that is not the 4080 SUPER, the stock baseline recorded, and the owner's
window written down. Any cell missing means the answer is "not this window".

---

## 5. Phase B — the guest

### 5.1 Route 1 (recommended): nvdriver's own runner

`tools/vm/run_vfio_guest.py` is the documented path
(`GPU_BRINGUP_GUIDE.md`:96-127) [I] and it does the parts that are easy to get
wrong: per-GPU advisory locks, same-slot multi-function binding, digests of the
tree/ignored inputs/host userspace/host firmware before and after, atomic
`report.json` with `state`, `phase`, `bindings`, `teardown_unconfirmed` and
`live_children`, and **no automatic rebind**.

Prerequisites on build-host, all `[OWNER]`:

1. A pinned clone of the nvdriver tree at `1980a84` on the host (the same pin
   item 27 audited), plus a build of `kernel-open/nvidia_rs.ko` against the
   host's running kernel (`7.0.0-43-generic` per
   `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md`:5). Whether this
   pin builds on that kernel is **[U]**; it is settled by the build, before the
   window, not during it.
2. A stock module directory that is **not** world-writable: `--stock-kmods-dir`
   pointing at a root-owned copy of the stock 580 modules including
   `nvidia-uvm.ko` (`/var/tmp/...`, never `/tmp`; `GPU_BRINGUP_GUIDE.md`:127)
   [I]. A missing `nvidia-uvm.ko` makes the default suite refuse while preparing
   — which is the safe failure, not a workaround prompt.
3. An `--out-dir` that does not exist yet, resolves outside the checkout and
   `/usr`, and is not group/other-writable.
4. KVM and `vfio-pci` usable on the host.

Invocation shape for this card:

```sh
# [OWNER] whole block. Run in the window only, with a second SSH session open.
sudo python3 tools/vm/run_vfio_guest.py \
  --bdf 0000:<BDF> \
  --modparams 'pci_target=0000:<BDF> runtime_engines=1 uvm_sysfs_compat=1' \
  --stock-kmods-dir /var/tmp/stock-580-kmods \
  --out-dir /var/tmp/vfio-ada-<utc-stamp> \
  --timeout 900 \
  --cmd 'timeout -k 5 600 /run/rustilio-engine check-cuda 0'
```

- `driver_version=` is deliberately **not** in `--modparams`; under VFIO the
  guest loads the pinned module and the engine reads the kernel banner, so the
  parameter would only add a mismatch source. If the module insists on the
  userspace version, it belongs there and the version must equal the host's
  installed 580.x — **[U]** until the first prepare-phase run says so.
- Ada needs no `ga10x_gsp=1` (that is the Turing/V100-era switch in the guide's
  example, `GPU_BRINGUP_GUIDE.md`:121-124) [I].
- `--romfile` / `--acpi-rom` are the fallbacks for boards whose option ROM
  cannot be read or whose firmware hangs on it (`GPU_BRINGUP_GUIDE.md`:127) [I].
  Consumer Ada in a Dell slot is a plausible candidate; treat a guest that never
  reaches the GPU as "try the ROM path", not "retry the same command".
- `--home-mount` contents are **not** digested, so a pass produced through one is
  not same-workload evidence (`GPU_BRINGUP_GUIDE.md`:127) [I]. Put the engine
  binary in the guest image or a dedicated `--extra-blk`, not a shared home.

### 5.2 Route 2 (fallback): manual QEMU/`libvirt`

Only if the runner refuses the group for a reason the owner judges fixable and
accepts the extra work. The manual path must reproduce what the runner does for
free, in this order, and every step is `[OWNER]`:

1. Unbind all same-slot members from `nvidia` (GPU, then audio).
2. Set `driver_override` to `vfio-pci` per member, then bind them to `vfio-pci`.
3. Start QEMU with `-device vfio-pci,host=<BDF>` per member, the guest kernel and
   the staged `nvidia_rs.ko` plus stock userspace.
4. On exit, §7 D-1..D-3 by hand.

Route 2 has no locks, no digests and no `report.json`. If it is used, the run
produces weaker evidence and §9 must say so.

---

## 6. Phase C — acceptance inside the guest

### 6.1 The gate command

```
cargo run --locked --release --features cuda -- check-cuda 0
```

for a source build in the guest, or the pre-built binary with the same
arguments. The pass condition is **exit 0 and a stdout line matching
`^CUDA parity PASS `** — not a grep for `PASS`
(`docs/research/alternate-driver-support/04-ci-runner-infra.md` §7.2) [I]. No
retry: a timeout is a stop signal, and a flaky first acceptance is recorded as
three separate attempts, not retried into green.

The banner cell the run must report is
`driver=nvdriver (proc_version)`:

```
device 0: NVIDIA GeForce RTX 4080 SUPER, sm_89, driver=nvdriver (proc_version), nvrtc=<maj>.<min>
```

`src/driver.rs:19` matches nvdriver's `/proc/driver/nvidia/version` banner marker
`(nvdriver clean-room Rust)`; the module prints it at
`kernel-open/nvidia/rmapi_node.c:1545` [I]. A banner reading `proprietary` inside
the guest means stock `nvidia.ko` is still bound and the run measured nothing
about nvdriver. `RUSTILIO_CUDA_DRIVER=nvdriver` turns that into a hard assertion
(`src/driver.rs:16`, `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md`:35-36)
[I] — use it.

### 6.2 What the engine does and does not touch

`Cuda::new` opens the device, reads name and compute capability, compiles the
kernel with each installed NVRTC generation newest-first and loads the first PTX
the driver accepts, then loads three functions and creates one stream
(`src/cuda.rs:40-91`) [I]. Ada is `sm_89`; the pinned nvdriver tree has the MMU
V2, `0xc9c0` compute and Ada GSP paths, so this call set is inside the covered
surface (`docs/research/nvdriver-ada.md` §3-§5) [I].

### 6.3 The two probes `check-cuda` does not print

Attribute 115 and primary-context behaviour are the two cells item 27 could not
settle, and neither is in the engine's output. Close them one of two ways:

- **Preferred:** a small standalone probe (`cuDeviceGetAttribute(115)`, then
  `cuDevicePrimaryCtxRetain`/`cuCtxCreate_v2`) run in the same guest after the
  gate passes, recorded verbatim.
- **Acceptable:** open it as an engine item so `check-cuda` prints the attribute,
  and re-run the window.

An all-`NOT_RUN` matrix or a "should work" sentence is not an acceptable
substitute; that is the same reasoning item 16 used to avoid writing a fake
matrix (`docs/qa/automated-runs/2026-12-24-item-16.md`:36-40) [I].

---

## 7. Phase D — rollback

Evidence first: copy `report.json`, `serial.log`, `dmesg`, the guest log and the
§4 record off the host before touching anything (`04-ci-runner-infra.md` §6.9)
[I].

### D-1 — establish the post-run state (inspect-only unless noted)

<!-- inspect-only -->
```sh
$ ls -l /sys/bus/pci/devices/0000:<BDF>/driver
$ cat /sys/bus/pci/devices/0000:<BDF>/driver_override
$ ls -l /dev/vfio/ 2>&1
$ pgrep -a qemu-system-x86_64
$ cat /var/tmp/vfio-ada-<utc-stamp>/report.json
```

Read `report.json` fields before acting: `state` (`passed`/`failed` are the only
verdicts), `phase` (`prepare` means nothing was locked, unbound or started),
`teardown_unconfirmed` and `live_children`. A **stuck bind or a host taint means
the sysfs clear was skipped** and `driver_override` is still set with no recovery
command printed (`GPU_BRINGUP_GUIDE.md`:127) [I]. In that case do not write sysfs
at all: stop, and reboot at the owner's decision.

### D-2 — restore the host driver

**Primary path: reboot.** `[OWNER]`. A reboot clears `driver_override`, re-probes
the card with the stock `nvidia` module and restarts the enabled model unit. It
is also the only path nvdriver's rules endorse after `vfio-pci` touched the card
("never rebind … unless explicitly required and verified clean",
`/tmp/nvdriver-src/AGENTS.md` §1 step 7) [I]. Automation must never issue it
(`RUNNER-CONTRACT.md` lines 23-25; `04-ci-runner-infra.md` §6.10) [I].

**Exception: manual rebind without reboot.** `[OWNER]`, only when D-1 shows a
clean teardown, no taint, no live child, and the owner accepts the risk. Order:
unbind each member from `vfio-pci`, clear each `driver_override`, then bind back
to `nvidia`; if the probe does not take, reboot rather than repeat the bind.

### D-3 — restore the service and verify

```sh
# [OWNER]
sudo systemctl start strata-qwen4-unc-ad-q4km.service
systemctl is-active strata-qwen4-unc-ad-q4km.service
ss -ltnp | grep ':8090'
```

```sh
# [D] read-only device check for the owner, after the units are up
$ nvidia-smi --query-gpu=name,memory.used,driver_version,compute_cap --format=csv,noheader
```

Expected: unit `active`, the `:8090` listener back, VRAM held again near 15.7 GB
(the loader takes time; `docs/qa/2026-12-24-cuda-device-parity-build-host.md`:43-47
records the same reload behaviour) [I]. A card that is missing after two cold
boots, or `cuInit` 999, is §8's stop, not a retry.

### D-4 — rollback failure modes

| Symptom | Cause | Action |
| --- | --- | --- |
| `driver_override` still set, no printed clear command | bind timeout or host taint: the runner skipped the clear on purpose | do not write sysfs; reboot |
| `/dev/vfio/*` still open | QEMU did not exit | stop the guest by the owner's means, re-run D-1 |
| card absent after reboot | probe did not complete | second cold boot; then BMC/power-cycle decision is the owner's |
| `nvidia-smi` hangs | classic driver wedge (`04-ci-runner-infra.md` §6.10) | stop, capture dmesg, no sysfs reset |

---

## 8. Stop conditions

Stop immediately, preserve logs, do not retry, when any of these appears — the
list is `04-ci-runner-infra.md` §6.10 [I], unchanged for this host:

- kernel oops, panic, or a new taint bit; an `Xid`, `Devinit DMA retained`, or
  `GSP-RM not confirmed stopped` line;
- a `D`-state process touching `nvidia*`, or an `nvidia-smi`/CUDA command that
  times out;
- an unload that does not return in ~15 s (the 2026-12-10 livelock is the model);
- the card missing after two cold boots, or `cuInit` 999;
- hwmon at or above 80 °C;
- the runner preflight reporting a vermagic mismatch, a missing node, or a
  non-`live` `initstate`.

On a stop: no sysfs GPU reset, no `release_retained` write, no
`reboot`/`poweroff` from automation. Capture `dmesg`, the serial console, the
module parameters and the bundle; the owner decides whether a power cycle is
warranted.

---

## 9. What this runbook does not claim

- No build-host IOMMU group, IOMMU enablement, BDF, ACS state, iGPU presence or
  console path. Every one of those is an empty §4 cell.
- No nvdriver result on Ada: no `check-cuda` run, no attribute 115, no primary
  context, no NVRTC generation.
- No throughput, memory, sustained-run or multi-device claim; no quantized
  kernel claim.
- No approval to use build-host for CI. The lane decision (L12) stands; this is a
  manual window, and a green guest run does not by itself create a lane.
- Nothing about the host's model service under VFIO beyond "it must be stopped
  and restarted", which is the outage the window costs.

---

## 10. Gate: commands inspect-only

The item's gate is satisfied by construction and by audit:

- Phase A (§A-1..A-4) and D-1 are the only `[I]` blocks. They read PCI config,
  `/proc`, `/sys` and files; they open no `/dev/nvidia*`, write no sysfs
  attribute, load no module and start no unit. The single `sudo` is `dmesg`,
  which reads the ring buffer.
- Every mutating command in §5, §7 and §8 is labelled `[OWNER]` (or `[D]` for
  the post-restore `nvidia-smi` read) and is explicitly out of scope for an
  automated run.
- This run executed **none** of them: build-host was unreachable from the
  development host (`ssh 192.0.2.10:22`, banner-exchange timeout), so even
  the `[I]` set has no output in this document. The run log records the one
  connection attempt and nothing else.

The audit that was run on this file (result: 5 blocks, 24 commands, 0
violations) matched every `$` line in the marked blocks against: shell
redirection, a pipe into a writer (`tee`/`dd`/`sh`), `sudo` with any argument
other than `dmesg`, `modprobe`/`insmod`/`rmmod`/`depmod`, package managers, VM
launchers, `bind`/`unbind`, `driver_override` writes, `echo`, `sysctl -w`,
`systemctl start/stop/restart/enable/disable/mask`, `reboot`/`poweroff`,
`mokutil --import/--delete/--enroll`, and `rm`/`mv`/`chmod`/`chown`/`dd`. The
placeholders `<BDF>` and `<utc-stamp>` were normalised first so their `>` is not
read as a redirect. Read-only process inspection (`pgrep`, `ps`, `lsof`,
`fuser`) is allowed and is the only reason a launcher name appears in an `[I]`
block.

A reader can re-audit with `grep -n '\[I\]' docs/research/vfio-nvdriver-runbook.md`
and the `<!-- inspect-only -->` markers above each `[I]` block.

---

## 11. Open questions

| # | Question | Settles it |
| --- | --- | --- |
| O1 | Is the 4080 SUPER alone in its IOMMU group, or does the group hold a different-slot device? | A-2e |
| O2 | Does build-host have a non-NVIDIA console path (iGPU, serial, BMC)? | A-1a + owner |
| O3 | Does the `1980a84` pin build against `7.0.0-43-generic`? | the build, before the window |
| O4 | Does the Ada option ROM need `--romfile`/`--acpi-rom`? | first guest launch |
| O5 | Which NVRTC generation does the Ada nvdriver module accept? | the `nvrtc=` cell in the guest banner |
| O6 | Attribute 115 and primary context on AD10x | §6.3 probe |
| O7 | Does the owner re-affirm a build-host window at all? | owner, in writing |

---

## 12. Sources

| Source | Used for |
| --- | --- |
| `docs/research/alternate-driver-support/04-ci-runner-infra.md` §2, §6, §7 | host decision L12, install/rollback runbook, gate command and pass string, stop conditions |
| `docs/research/nvdriver-ada.md` §3-§8 | the Ada coverage and the two open device cells |
| `docs/qa/2026-12-24-cuda-device-parity-build-host.md` | build-host stock baseline, VRAM held, service restart behaviour |
| `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md` | build-host kernel, driver 580.196.07, toolkit generations, driver banner assertion |
| `docs/qa/automated-runs/2026-12-24-item-16.md` | the "no invented result" precedent |
| `ops/ci/nvdriver-lane/README.md` | lane kit context; why a module swap is host-global |
| `/tmp/nvdriver-src/docs/GPU_BRINGUP_GUIDE.md`:96-127 | VFIO prerequisites, same-slot group rule, runner contracts, ROM fallbacks |
| `/tmp/nvdriver-src/AGENTS.md` §1 | the no-rebind-without-verification rule |
| `/tmp/nvdriver-src/kernel-open/nvidia/rmapi_node.c`:1545 | the banner marker the engine matches |
| `src/cuda.rs:40-91`, `src/driver.rs:16-20` | what `check-cuda` opens, compiles and prints |
