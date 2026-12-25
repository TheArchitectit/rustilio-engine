# Sprint 05 — first green run and evidence

**Goal:** produce acceptance evidence from the provisioned lane.
**Owner:** CI operator + independent auditor.
**Depends on:** Sprint 04.
**State:** BLOCKED.
**Branch scope:** the lane workflow is currently inert at
`ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`. This sprint does not assume a
separate CI-wiring branch exists or that the workflow is enabled; enabling it is
a separate reviewed step that must land first. Once enabled, the evidence runs
need only that workflow and host access. They do not depend on `.devgate/`,
`docs/ci.md`, or `.github/workflows/specs.yml`.

## Steps

1. Run the workflow three times on the provisioned host. No retry-to-green: a red
   run is recorded, not hidden.

   ```sh
   gh workflow run cuda-nvdriver.yml --ref <branch>
   gh run watch
   gh run list --workflow cuda-nvdriver.yml --limit 5
   ```

2. For each run, require exit 0 and the exact line
   `CUDA parity PASS (atol=0.00001, rtol=0.00001)`. The constants are `1e-5f32`
   (`src/main.rs:89-90`) and Rust's `Display` prints them positionally
   (`src/main.rs:176`), so `1e-5` in a gate never matches. Gather the URLs.

3. Assemble the evidence bundle defined in
   `docs/research/alternate-driver-support/04-ci-runner-infra.md` Sec.7.6:
   - the static engine base `6c90caa` (diff base) and the workflow run id;
   - the nvdriver run-start SHA recorded at this task's start, kept separate
     from the static engine base;
   - host name, kernel, `uname -a`;
   - driver version, `/proc/driver/nvidia/version`;
   - nvdriver module SHA-256, module parameters, and `srcversion` only if the
     build emitted one (not authoritative across builds);
   - stock userspace version and NVRTC version;
   - device name and compute capability;
   - exact command, exit status, whether device execution occurred;
   - the parity delta lines;
   - the offline negative result: the forced driver-kind mismatch through
     injected sources and fakes, recorded off-device, non-zero with no parity
     line. Do not run a negative case on the lane host.

4. Attach the recorded offline negative result to the bundle. If the forced
   mismatch printed the parity line off-device, the instrumentation is not
   acceptance evidence; fix the test, not the record. The lane host never runs
   the negative path.

5. Record the tested cell in `docs/qa/<YYYY-MM-DD>-nvdriver-lane.md` and in the
   research index. Name the driver, device, and model path; do not generalise.

## Acceptance

- 3/3 green runs with the exact pass line.
- The evidence bundle is complete and its fields are measured, not assumed.
- The offline negative case fails closed and is recorded as off-device work.
- No document claims support beyond the recorded cell.

## Stop conditions

- Any run that did not execute device code: mark `NOT_RUN`, name the owner, and
  do not count it as green.
- Driver version, userspace or image digest differs from the recorded cell: stop;
  the run is not the cell the lane intended to test.
- The source identity moved during the run, or `--verify-only --expect` fails at
  handoff: do not pass the claim on the moved tip. Drift invalidates the current
  claim and review. Report the drift and cite the exact SHAs reviewed as
  history; history is never carried forward as a current claim, and the run is
  evidence only for the SHA it recorded.

## Handoff

Sprint 06 decides promotion. Until then the workflow stays manual-only and
advisory.
