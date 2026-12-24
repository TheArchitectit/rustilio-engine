# Sprint 05 — first green run and evidence

**Goal:** produce acceptance evidence from the provisioned lane.
**Owner:** CI operator + independent auditor.
**Depends on:** Sprint 04.
**State:** BLOCKED.
**Branch scope:** `.github/workflows/cuda-nvdriver.yml` is present on this
branch, so the evidence runs need only that workflow and host access. They do
not depend on `.devgate/`, `docs/ci.md`, or `.github/workflows/specs.yml`.

## Steps

1. Run the workflow three times on the pinned host. No retry-to-green: a red
   run is recorded, not hidden.

   ```sh
   gh workflow run cuda-nvdriver.yml --ref <branch>
   gh run watch
   gh run list --workflow cuda-nvdriver.yml --limit 5
   ```

2. For each run, require exit 0 and the exact line
   `CUDA parity PASS (atol=1e-5, rtol=1e-5)`. Gather the URLs.

3. Assemble the evidence bundle defined in
   `docs/research/alternate-driver-support/04-ci-runner-infra.md` §7.6:
   - source commit and workflow run id;
   - host name, kernel, `uname -a`;
   - driver version, `/proc/driver/nvidia/version`;
   - nvdriver module SHA-256, `srcversion`, module parameters;
   - stock userspace version and NVRTC version;
   - device name and compute capability;
   - exact command, exit status, whether device execution occurred;
   - the parity delta lines;
   - the negative test (`check-cuda 99`) result: non-zero, no parity line.

4. Check the negative test in the same job output. If it printed the parity
   line, the run is not acceptance evidence.

5. Record the tested cell in `docs/qa/<YYYY-MM-DD>-nvdriver-lane.md` and in the
   research index. Name the driver, device, and model path; do not generalise.

## Acceptance

- 3/3 green runs with the exact pass line.
- The evidence bundle is complete and its fields are measured, not assumed.
- The negative test fails closed.
- No document claims support beyond the recorded cell.

## Stop conditions

- Any run that did not execute device code: mark `NOT_RUN`, name the owner, and
  do not count it as green.
- Driver version or image digest differs from the pin: stop; the cell is not
  the one the lane intended to test.

## Handoff

Sprint 06 decides promotion. Until then the workflow stays manual-only and
advisory.
