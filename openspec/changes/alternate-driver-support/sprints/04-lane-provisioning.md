# Sprint 04 — lane provisioning

**Goal:** stand up the advisory `gpu-nvdriver` runner on dedicated hardware so
the accepted experiment can run unattended.
**Owner:** infrastructure operator (infra-info) + engine lead.
**Depends on:** Sprint 03 pass; an infra owner and a dedicated host/VM.
**State:** BLOCKED.
**Branch scope:** steps 1–3 use only this checkout's `ops/ci/nvdriver-lane`
kit and an `infra-info` checkout. They do not use `.devgate/`, `docs/ci.md`, or
the CI-wiring branch, so they can run from a clean clone of `main`. The image
build requires a host with podman; this checkout's host has none, so build on the
designated podman host (never a GPU target).

## Hard constraints

- Target a dedicated, single-tenant, headless GPU host or a disposable VFIO VM.
  Never build-host (no GPU), build-host, or the development workstation.
- The lane label is `gpu-nvdriver` only. Never add `ci-runner`, `fleet`,
  or a generic `gpu` label.
- The lane never installs, loads, or unloads a driver. The kernel module belongs
  to the host.
- No podman socket, no extra capabilities, no fork/PR triggers.

## Steps

1. Review and apply the patch on a branch in `infra-info` (set `INFRA` to your
   checkout):

   ```sh
   cd "$INFRA"
   git switch -c work/nvdriver-lane
   git apply /path/to/rustilio-engine/ops/ci/nvdriver-lane/infra-info.patch
   bash scripts/test-build-host-lane-runner.sh
   ```

   The hermetic suite must pass, including the fail-closed device check. This is
   plain `infra-info` shell; no DevGate tooling is involved.

2. Stage the stock 580 userspace and CUDA 12.8 NVRTC out of band (they are not
   redistributed here), then build and record the image. Build on a host with
   podman (the development host has none; use the podman host, e.g. build-host) and
   load the result on the GPU host:

   ```sh
   cd /path/to/rustilio-engine
   podman build -t localhost/devgate-runner-nvdriver:local ops/ci/nvdriver-lane
   podman inspect --format '{{.Id}}' localhost/devgate-runner-nvdriver:local
   ```

   The build fails closed if a required library is missing or a stub
   `libcuda.so` is present.

3. Load the image on the GPU host:

   ```sh
   podman save localhost/devgate-runner-nvdriver:local | ssh root@<gpu-host> podman load
   ```

4. Install the runner. The wrapper and unit are the fleet's; the GPU lane adds a
   host-prefix drop-in so the runner is not named `build-host-build-host-*`:

   ```sh
   install -m 700 "$INFRA/scripts/build-host-lane-runner-start.sh" /usr/local/bin/
   install -m 644 "$INFRA/scripts/systemd/build-host-lane@.service" /etc/systemd/system/
   # Non-interactive drop-in: `systemctl edit` is not scriptable.
   install -d /etc/systemd/system/build-host-lane@nvdriver.service.d
   printf '%s\n' '[Service]' 'Environment=DEVGATE_RUNNER_HOST_PREFIX=gpu01' \
     > /etc/systemd/system/build-host-lane@nvdriver.service.d/override.conf
   systemctl daemon-reload
   DEVGATE_GPU_HOST=1 bash "$INFRA/scripts/install-build-host-lanes.sh"
   ```

5. Verify the host contract before trusting a job:

   ```sh
   test -c /dev/nvidiactl && test -c /dev/nvidia0 && test -c /dev/nvidia-uvm
   cat /sys/module/nvidia/initstate        # live
   cat /sys/module/nvidia_uvm/initstate    # live
   lsmod | grep '^nvidia_rs'
   ! lsmod | grep -E '^nvidia(_uvm|_modeset|_drm)?\b'
   systemctl status build-host-lane@nvdriver.service --no-pager
   ```

   The wrapper exits 6 if the three nodes are missing. Do not set
   `DEVGATE_GPU_DEVICE_CHECK=0` in production.

6. Trigger the workflow manually and confirm it reaches the runner:

   ```sh
   gh workflow run cuda-nvdriver.yml --ref <branch-with-the-workflow>
   gh run list --workflow cuda-nvdriver.yml --limit 3
   ```

7. Update the infra runbook with the host, runner name, image digest, and
   rollback. `docs/ci.md` lives on the CI-wiring branch; if that branch has
   landed, update it there as well.

## Acceptance

- The runner is online with only `gpu-nvdriver`; `systemctl` shows it running.
- The workflow's host preflight passes; the gate step runs.
- No CI file installs or loads a driver; no podman socket is mounted.
- The image digest is recorded in the runbook.

## Stop / rollback

- Device check fails (exit 6): fix the host (module, devnodes unit, firmware).
  Do not bypass the check.
- A stock module is still loaded: stop; the host is misconfigured.
- Rollback: `systemctl disable --now build-host-lane@nvdriver.service`, remove the
  container, leave the host driver untouched.

## Handoff

Sprint 05 runs the workflow three times and assembles the evidence bundle.
