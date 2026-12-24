# Sprint 02 — proprietary Pascal baseline

**Goal:** prove the engine's own sm_61 path works under the proprietary driver,
so a later nvdriver result is attributable.
**Owner:** hardware operator (approved host) + independent auditor.
**Depends on:** Sprint 01 green; owner decision D-4 (host/expiry).
**State:** BLOCKED — needs approved hardware access.

## Preconditions

- An approved host with a Pascal GPU (sm_61) and the pinned CUDA 12.8 Update 1
  NVRTC visible to the loader. A newer toolkit (this host has 12.9.86) is
  recorded as drift: its run is a baseline observation, not acceptance, and the
  pin stays unresolved until 12.8 Update 1 is available. This repository has no
  hosted minutes; do not touch a shared production host.
- No package install, driver update, service restart, or workload interruption.
- No `.devgate/` or CI-wiring file is needed: every command here runs from the
  branch tree with the Rust toolchain alone.
- The exact source revision is recorded before the run.

## Steps

1. Record the environment:

   ```sh
   git rev-parse HEAD
   uname -r
   nvidia-smi
   nvidia-smi --query-gpu=name,driver_version,compute_cap --format=csv,noheader
   cat /proc/driver/nvidia/version
   ldconfig -p | grep -E 'libcuda\.so\.1|libnvrtc\.so\.12'
   ```

   Record the NVRTC version from the toolkit package (`pacman -Q cuda`,
   `dpkg -l | grep cuda-toolkit`, or the toolkit's `version.json`). Do not infer
   it from `nvidia-smi`'s CUDA maximum.

2. Run the gate twice, capturing both runs:

   ```sh
   cargo run --locked --release --features cuda -- check-cuda 0 2>&1 | tee /tmp/baseline-1.log
   echo "rc=${PIPESTATUS[0]}" | tee -a /tmp/baseline-1.log
   cargo run --locked --release --features cuda -- check-cuda 0 2>&1 | tee /tmp/baseline-2.log
   echo "rc=${PIPESTATUS[0]}" | tee -a /tmp/baseline-2.log
   ```

   Every `rc` must be `0` and each log must contain the exact line
   `CUDA parity PASS (atol=1e-5, rtol=1e-5)`.

3. Prove the enforcement path on the same host:

   ```sh
   RUSTILIO_CUDA_DRIVER=nvdriver cargo run --locked --release --features cuda -- check-cuda 0 \
     2>&1 | tee /tmp/forced-mismatch.log
   echo "rc=${PIPESTATUS[0]}" | tee -a /tmp/forced-mismatch.log
   ```

   It must exit non-zero, must name the forced kind, and must not contain the
   parity line. This proves the probe fails closed rather than falling back.

4. Write `docs/qa/<YYYY-MM-DD>-pascal-proprietary-baseline.md` with:
   - the exact source hash, host, GPU, driver, NVRTC and kernel;
   - the command line and exit status of each run;
   - the parity delta lines;
   - the forced-mismatch result;
   - evidence labels (measured / inspected / inferred / unverified).

## Acceptance

- Steps 2 and 3 both behave as specified; logs retained.
- The QA note names the tested cell (driver version, device, model path) and
  does not generalise beyond it.

## Stop conditions

- Any non-zero run, missing parity line, or data delta outside
  `1e-5 + 1e-5·|cpu|`: stop. Record the failure. Do not install or change a
  driver to "fix" it.
- A missing NVRTC: report as `NOT_RUN` with the blocker; do not install the
  toolkit without approval.

## Handoff

Sprint 03 may proceed only if this sprint is green. Its evidence bundle must
cite this baseline note, because the VFIO guest must reproduce the stock result
first.

## Non-claims

A proprietary Pascal pass proves the engine's sm_61 path on one cell. It says
nothing about nvdriver, and it does not close the `DEV-01` parity cell.
