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
| `infra-info.patch` | Review text for the four `infra-info` changes (lane case, gated inventory, hermetic test, runbook section). **Not applied.** |
| `../../.github/workflows/cuda-nvdriver.yml` | The workflow; manual-only, label `gpu-nvdriver`, never on `pull_request` |

The DevGate wiring (`.devgate/`, `.github/workflows/specs.yml`, `docs/ci.md`,
`.guardrails/scope.json`) lives on the CI-wiring branch. On a main-based clone
the overlay rules and disposition ledger are inert until it merges; the
workflow and the image template are usable regardless.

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
   the image. The wrapper exits 6 if the nodes are missing.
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
image are a safe way to produce that evidence, not evidence itself.
