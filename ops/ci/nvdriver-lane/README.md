# nvdriver acceptance lane — setup kit (not provisioned)

This directory is the deployment kit for the advisory CUDA lane described in
[`docs/research/alternate-driver-support/04-ci-runner-infra.md`](../../../docs/research/alternate-driver-support/04-ci-runner-infra.md).
Nothing here has been applied to `infra-info`, and no GPU host is enrolled.

## Safety first

A kernel module is host-global: it cannot be namespaced, containerized or
scoped to a job. Loading `nvidia_rs` unloads the stock driver for every process
on the machine. **Do not** deploy this lane on `build-host`, on `build-host`, on the
shared development workstation, or on any host with an interactive user or a
model server. Use a dedicated, single-tenant, headless GPU host, or a
disposable VFIO guest on one. The nvdriver project says the same
(`README.md`, `CONTRIBUTING.md`); a failed bring-up can hang the host or leave
the card unusable until a power cycle.

The two cards on the development host are GP102 (`10de:1b06`) and GP104
(`10de:1b80`). Both are excluded from nvdriver's cold-POST opt-in on master,
so they are **not** valid targets for an unattended CI lane; they are targets
for a manual, warm-handoff experiment only.

## What is included

| File | Purpose |
| --- | --- |
| `Containerfile` | Image template: the existing rustilio runner image plus the stock NVIDIA userspace and NVRTC 12.8, with fail-closed build checks |
| `preflight.sh` | Inspect-only host preflight (six checks, read-only, fail closed). It installs, loads or restarts nothing and writes no file |
| `infra-info.patch` | Review text for the four `infra-info` changes (lane case, gated inventory, hermetic test, runbook section). **Not applied.** |
| `../../.github/workflows/cuda-nvdriver.yml` | The workflow; manual-only, label `gpu-nvdriver`, never on `pull_request` |

The DevGate wiring (`.devgate/`, `.github/workflows/specs.yml`, `docs/ci.md`,
`.guardrails/scope.json`) lives on the CI-wiring branch. On a main-based clone
the overlay rules and disposition ledger are inert until it merges; the
workflow and the image template are usable regardless.

## Host preflight

`preflight.sh` is the inspect-only half of the provisioning contract: it answers
"is this host already the host the lane needs" and nothing else. It reads
`/proc/modules`, `/sys/module/{nvidia,nvidia_uvm}/initstate`,
`/proc/driver/nvidia/version`, the three `/dev` nodes and the kernel log. It
writes no file, installs nothing, builds or loads no module, unloads nothing and
touches no service — so a failing check is a blocked NOT_RUN for the owner, not
something the script repairs.

```sh
ops/ci/nvdriver-lane/preflight.sh --dry-run   # print the plan, read nothing
ops/ci/nvdriver-lane/preflight.sh             # read-only check on the host
```

| Check | Assertion | Exit |
| --- | --- | --- |
| C1 | `/proc/modules` lists `nvidia_rs` | 10 |
| C2 | no stock `nvidia`, `nvidia_uvm`, `nvidia_modeset`, `nvidia_drm` loaded | 11 |
| C3 | both `initstate` files are `live` | 12 |
| C4 | the version banner carries `(nvdriver clean-room Rust)` and the `580.` pin | 13 |
| C5 | `/dev/nvidiactl`, `/dev/nvidia0`, `/dev/nvidia-uvm` are character devices | 14 |
| C6 | the kernel log has no oops, no `Xid`, no `Devinit DMA retained`, no `GSP-RM not confirmed` | 15 |

Every check runs and reports; the **first** failing check sets the exit code, and
the run ends with `preflight: BLOCKED (exit N)`. `64` is a usage error. The check
list is `04-ci-runner-infra.md` §3.7 items 1-5 and 8; item 6 (a CUDA probe) is
device work and belongs to `check-cuda`, and item 7 (hwmon recording) is an owner
observation, not a gate.

Two flags exist only for the repository test
(`tests/nvdriver_lane_preflight.rs`), which runs the script against fixture
trees: `--root DIR` reads a prepared directory instead of `/`, `--node-mode
present` relaxes C5 to "the path exists" because an unprivileged test cannot
create device nodes, and `--dmesg-file FILE` replaces `dmesg`. **Never** use
`--node-mode present` for a lane decision.

The workflow calls this script as its single host gate
(`.github/workflows/cuda-nvdriver.yml`, step "Host preflight"). The step before
it asserts the lane cannot change the driver — the runner is not root,
`/lib/modules` is not writable, `dkms` is absent — so a red preflight is a
NOT_RUN to hand back, never something the job repairs. The workflow is
`workflow_dispatch` only: no timer, no `pull_request`, and no step is
`continue-on-error`. `tests/nvdriver_workflow_policy.rs` enforces that wiring,
so removing the script from the workflow turns the Rust gate red rather than
silently reverting to inline copies.

## Provisioning outline

1. **Record the stock baseline first.** On the target GPU host or VFIO guest,
   run `cargo run --locked --release --features cuda -- check-cuda 0` under the
   proprietary driver and require `CUDA parity PASS`. A driver swap with no
   baseline confounds two unknowns.
2. **Build the image.** Extract the stock 580 userspace (`libcuda.so.1`,
   `libnvidia-ml.so.1`, `libnvidia-ptxjitcompiler.so.1`, `nvidia-smi`) and the
   CUDA 12.8 Update 1 NVRTC (`libnvrtc.so.12`, `libnvrtc-builtins.so.12.8`)
   into `userspace/` and `nvrtc/`, then build on a podman host:
   `podman build -t localhost/devgate-runner-nvdriver:local ops/ci/nvdriver-lane`
   and load it on the GPU host (`podman save | ssh | podman load`).
3. **Apply the infra patch by hand** after review. It adds an `nvdriver` lane
   case, an inventory entry gated by `DEVGATE_GPU_HOST=1`, hermetic assertions,
   and a runbook section. Keep the lane label `gpu-nvdriver` only; never add
   `ci-runner` or `gpu`.
4. **Install the runner** with `DEVGATE_RUNNER_HOST_PREFIX=gpu01`, work dir
   `/_work/nvdriver`, credentials `/var/lib/devgate/runner-config/nvdriver`.
5. **Verify the host contract:** `nvidia_rs` loaded with `runtime_engines=1`,
   `/dev/nvidia{ctl,0,-uvm}` present, both `/sys/module/nvidia*/initstate`
   `live`, no stock `nvidia*` modules loaded, stock 580 userspace and NVRTC in
   the image. `ops/ci/nvdriver-lane/preflight.sh` checks the host half of that
   read-only; the wrapper exits 6 if the nodes are missing.
6. **Run the workflow manually.** Require exit 0 and the exact line
   `CUDA parity PASS (atol=1e-5, rtol=1e-5)`. A red run is a result; do not
   retry it or weaken a step.
7. **Only after a green run** add a nightly schedule and open the promotion
   decision (D-5) as a separate change. The workflow is advisory until then.

## Rollback

`./uninstall.sh` from the nvdriver checkout, rebuild the initramfs, reboot, and
confirm the proprietary driver and `nvidia-smi` are back. Keep the stock
baseline log from step 1 so the rollback has a comparison. Full runbook:
[`04-ci-runner-infra.md`](../../../docs/research/alternate-driver-support/04-ci-runner-infra.md) §6.

## What this kit does not claim

No `check-cuda` run under nvdriver exists on any device. The workflow and the
image are a safe way to produce that evidence, not evidence itself. No preflight
has passed on a real `nvidia_rs` host: on the development host the script fails
closed (C1 no `nvidia_rs`, C2 stock modules loaded), which is the correct result
for a host running the proprietary driver, not a lane result.
