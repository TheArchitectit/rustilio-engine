# Sprint 04 — lane provisioning

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

**Goal:** stand up the advisory `gpu-nvdriver` runner on dedicated hardware so
the accepted experiment can run unattended.
**Owner:** infrastructure operator (infra-info) + engine lead.
**Depends on:** Sprint 03 pass; an infra owner and approved dedicated hardware
with an isolated single-GPU VFIO guest.
**State:** BLOCKED.
**Branch scope:** steps 1–3 use only this checkout's `ops/ci/nvdriver-lane`
kit and an `infra-info` checkout. They do not use `.devgate/`, `docs/ci.md`, or
the CI-wiring branch, so they can run from a clean clone of `main`. The image
build needs podman on a separately approved, non-shared, disposable build guest
that is not a device target. Do not run engine commands on this development or
any shared host, and do not use the current development host to build.

## Hard constraints

- Target an isolated disposable VFIO guest with exactly one assigned GPU on
  approved dedicated hardware. Bare-metal device work is forbidden. Require the
  GPU plan's verified watchdog, switched PDU, restart alerts, and a named owner
  with window and recovery authority before the window opens. Never a
  development workstation, a CI host without the specifically assigned GPU, or
  any shared host.
- The lane label is `gpu-nvdriver` only. Never add `devgate-rustilio`, `fleet`,
  or a generic `gpu` label.
- The runner is pre-provisioned with the driver inside the approved disposable
  VFIO guest; the physical host stays untouched. No module install, load, or
  unload occurs on the physical host, and the lane never performs one.
- No podman socket, no extra capabilities, no fork/PR triggers.

## Steps

1. Review and apply the patch on a branch in `infra-info` (set `INFRA` to your
   checkout):

   ```sh
   cd "$INFRA"
   git switch -c work/nvdriver-lane
   git apply <drop>/ops/ci/nvdriver-lane/infra-info.patch
   # <drop> = the local infra-info/ drop (the drop patch carries the infra
   # checkout's real unit and script names; the tracked tree keeps only
   # schematic names - D-REV-1)
   bash scripts/test-[ci-node]-lane-runner.sh
   ```

   The hermetic suite must pass, including the fail-closed device check. This is
   plain `infra-info` shell; no DevGate tooling is involved.

2. Stage the stock 580 userspace and CUDA 12.8 NVRTC out of band (they are not
   redistributed here), then build and record the image. The image build must be
   separately approved and run on a non-shared, disposable build guest that is
   not a device target; it must not run on this development host or any shared
   host. On the approved disposable build guest only, then load the result in
   the approved VFIO guest:

   ```sh
   cd /path/to/rustilio-engine
   podman build -t localhost/devgate-runner-nvdriver:local ops/ci/nvdriver-lane
   podman inspect --format '{{.Id}}' localhost/devgate-runner-nvdriver:local
   ```

   The build fails closed if a required library is missing or a stub
   `libcuda.so` is present.

3. Load the image in the approved disposable VFIO guest:

   ```sh
   podman save localhost/devgate-runner-nvdriver:local | ssh root@<vfio-guest> podman load
   ```

4. Install the runner. The wrapper and unit are the fleet's; the GPU lane adds a
   host-prefix drop-in so the runner is not named `[ci-node]-*`:

   ```sh
   install -m 700 "$INFRA/scripts/[ci-node]-lane-runner-start.sh" /usr/local/bin/
   install -m 644 "$INFRA/scripts/systemd/[ci-node]-lane@.service" /etc/systemd/system/
   # Non-interactive drop-in: `systemctl edit` is not scriptable.
   install -d /etc/systemd/system/[ci-node]-lane@nvdriver.service.d
   printf '%s\n' '[Service]' 'Environment=DEVGATE_RUNNER_HOST_PREFIX=[gpu-node]' \
     > /etc/systemd/system/[ci-node]-lane@nvdriver.service.d/override.conf
   systemctl daemon-reload
   DEVGATE_GPU_HOST=1 bash "$INFRA/scripts/install-[ci-node]-lanes.sh"
   ```

5. Verify the guest contract before trusting a job:

   ```sh
   test -c /dev/nvidiactl && test -c /dev/nvidia0 && test -c /dev/nvidia-uvm
   cat /sys/module/nvidia/initstate        # live
   cat /sys/module/nvidia_uvm/initstate    # live
   lsmod | grep '^nvidia_rs'
   ! lsmod | grep -E '^nvidia(_uvm|_modeset|_drm)?\b'
   systemctl status [ci-node]-lane@nvdriver.service --no-pager
   ```

   The wrapper exits 6 if the three nodes are missing. Do not set
   `DEVGATE_GPU_DEVICE_CHECK=0` in production.

6. Only after the separately reviewed workflow enablement, trigger it manually
   and confirm it reaches the runner:

   ```sh
   gh workflow run cuda-nvdriver.yml --ref <enabled-workflow-ref>
   gh run list --workflow cuda-nvdriver.yml --limit 3
   ```

7. Update the infra runbook with the host, runner name, image digest, and
   rollback. Do not assume a separate CI-wiring branch; add the `docs/ci.md`
   update only once that documentation location is confirmed on the target
   branch.

## Acceptance

- The runner is online with only `gpu-nvdriver`; `systemctl` shows it running.
- The workflow's host preflight passes; the gate step runs.
- No CI file installs or loads a driver; no podman socket is mounted.
- The image digest is recorded in the runbook.

## Stop / rollback

- Device check fails (exit 6): stop and delegate to the recorded recovery
  authority. Do not bypass the check, and do not modify the host from here.
- A stock module is still loaded: stop and report to the recovery authority; do
  not change host modules from here.
- Rollback: `systemctl disable --now [ci-node]-lane@nvdriver.service`, remove the
  container. The physical host driver is untouched; recovery of the guest is the
  recovery authority's call.

## Handoff

Sprint 05 runs the workflow three times and assembles the evidence bundle.
