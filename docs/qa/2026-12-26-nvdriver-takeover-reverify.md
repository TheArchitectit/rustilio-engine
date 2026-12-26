# nvdriver takeover re-verification and first compute — 2026-12-26 (dev host)

Second supervised bring-up run on this cell, after the host returned to
stock across a power event (see `2026-12-26-nvdriver-module-build-attempt.md`
and `docs/BENCH.md`'s window log for the first window). This run re-verified
the takeover and the full `check-cuda 0` fixture gate on the same green
1.101.0-built module, and for the first time in the tracked record executed
a custom-compute workload — not only the fixtures — under `nvidia_rs`. It
also added a second, independently reproduced stock-autoload vector and a
procfs failure mode that the first window's runtime modprobe block had
masked.

No board identity, hostname, personal absolute path or other fingerprint is
in this note (D-REV-1). Raw logs and the custom test source stay outside the
tracked tree; the gitignored internal record is
`infra-info/qa/2026-12-26-nvdriver-takeover-first-compute.md`, and the
nvdriver clone's own running log carries the entry as HANDOFF 0-Y.

Evidence classes: command outcomes and the repeated compute results are
`measured` (what the commands printed, exit codes included); the two
root-cause readings are `inspected` (module-alias inspection, strace, dmesg)
over measured reproductions; the loaded/built srcversion match is
`inspected` (`modinfo`). Nothing here is `inferred`.

## What ran

Module state entering the run: `nvidia_rs.ko` installed and verified earlier
the same day (srcversion `853B3AF9D77157D9C292230`, built = loaded), Ada GSP
boot ucode already staged, stock stack active. All device-opening commands
ran under their own short foreground timeouts; driver-health checks (no oops
bit, no D-state NVIDIA threads) preceded every device action.

| # | Step | Result (`measured`) |
| --- | --- | --- |
| 1 | `./install.sh` with stock active | INSTALL EXIT 0, module verified; both bridges refused — dmesg: `exports duplicate symbol … (owned by nvidia)` |
| 2 | Stop `nvidia-persistenced`; rmmod stock stack (`nvidia_drm`, `nvidia_modeset`, `nvidia_uvm`, `nvidia`) | Clean unload; only the nvidia_rs trio remained |
| 3 | Re-run `./install.sh` with stock freshly unloaded | **Stock auto-reloaded mid-transition and recaptured the GPU**; same bridge refusal |
| 4 | Manual tight transition: rmmod stock → delete stale `/dev/nvidia{0,ctl,-uvm,-uvm-tools,-modeset}` → sysfs `bind` of the GPU to nvidia_rs → `modprobe nvidia_rs_uvm_bridge nvidia_rs_modeset_bridge` → `tools/bind_dev_nodes.sh --bind` | All exit 0; bridges loaded; DRM registered (heads=4 conns=7); "Rust PCI/DMA preparation complete; runtime engines armed for first open" |
| 5 | `timeout 25 nvidia-smi` | Exit 17: `Failed to initialize NVML: GPU access blocked by the operating system` — instantly, no hang |
| 6 | One clean full nvidia_rs stack reload with stock absent (bridges/drm/modeset → unbind → rmmod → modprobe) | `/proc/driver/nvidia/{params,gpus,capabilities,…}` appeared; GPU auto-bound via `pci_target=*`; bridges reloaded |
| 7 | `tools/bind_dev_nodes.sh --bind`; `timeout 25 nvidia-smi` | **Exit 0**, full board report: first-open GSP-RM bring-up succeeded (non-fatal RM_CONTROL statuses `0x56`/`0x57` logged on three command ids) |
| 8 | Custom CUDA vector-add binary (`nvcc` 12.4, `sm_89`): `cudaMalloc` + H2D + kernel launch + D2H + host-side exact verify, 1,048,576 lanes | **PASS 4/4 consecutive runs, exit 0, `max_err=0`**; kernel taint unchanged, no oops, no D-state throughout |
| 9 | Engine fixture gate `check-cuda 0` (binary from `05b6a12`, `--features cuda`, unchanged), three runs on the running nvidia_rs state with both bridges resident | **Exit 0 each run; `CUDA parity PASS` each run, all 14 fixture deltas `0.00000000e0`, generation tokens match the CPU reference incl. real EOS stops**; wall 0.16 s / 0.15 s warm, matching the first window's 0.16 s; identity line `driver=nvdriver (proc_version), nvrtc=12.4` |

## Root cause 1: the second stock-autoload vector (`inspected` over #3)

The first window recorded the PCI-modalias autoload (udev re-loading the
stock family after the installer's unload phase) and mitigated it with a
runtime `/run/modprobe.d` block. This run, without that block, reproduced
the recapture during the installer's reload phase and isolated a second,
independent vector: stock `nvidia.ko` carries `MODULE_ALIAS
char-major-195-*`, so after `rmmod nvidia` **any open of the stale
`/dev/nvidia0`/`/dev/nvidiactl` nodes** issues a module request that
re-loads the whole stock stack, which re-probes and recaptures the GPU. The
bridge "Exec format error" is a duplicate-symbol clash *owned by whichever
stack loads second*, not a vermagic or build defect. The tight transition
sequence (delete the stale nodes, bind immediately) closes the vector
without needing the runtime block; the `/run/modprobe.d` block from the
first window remains the documented long-window mitigation. With the
bridges resident, the direction reverses: stock then cannot load at all
(`owned by nvidia_rs_uvm_bridge`), which fails closed and is safe.

## Root cause 2: the procfs skip is sticky (`inspected` over #5/#6)

When `nvidia_rs` first loads while stock owns `/proc/driver/nvidia`, it logs
`already exists; skipping procfs tree`. A later stock rmmod removes the whole
tree; NVML then opens `/dev/nvidiactl` successfully but fails on
`capabilities/mig/{config,monitor}` ENOENT and reports "GPU access blocked
by the operating system" (strace record on file). One clean full reload of
the nvidia_rs stack with stock absent creates the procfs tree and NVML
works. Neither failure mode is a module defect; both belong to transition
orchestration and are recorded in the nvdriver HANDOFF for the install-path
follow-up.

## Standing consequence

- The custom-compute result (row 8) is the first non-fixture compute
  evidence on this cell: plain CUDA C++, no compatibility shim, exact host
  verification on every element. Row 9 re-proves the fixture gate on a
  differently assembled nvidia_rs state (both bridges resident this time;
  they were unloaded in the first window), so the fixture parity result no
  longer depends on one module assembly.
- The lane rows stay `PARTIAL` until a green run on the pre-provisioned CI
  host (`openspec/changes/nvdriver-cell-provisioning`); this dev-cell
  evidence does not deliver the lane.
- Trial semantics kept: `AUTOLOAD=0`, so stock returns on next boot; the
  takeover sequence above is the now-recorded re-entry procedure. This
  window closed with the lane deliberately **left on nvidia_rs** (owner
  direction: nvdriver primary, hardware tests as the code is written); the
  rollback path is in the gitignored window record. The autoload/procfs
  findings are named follow-ups for the install path, tracked in the
  nvdriver clone's HANDOFF, not silently patched here.
