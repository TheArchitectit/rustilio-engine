# Sprint 02 — proprietary Pascal baseline

**Goal:** prove the engine's own sm_61 path works under the proprietary driver,
so a later nvdriver result is attributable.
**Owner:** hardware operator (approved host) + independent auditor.
**Depends on:** Sprint 01 green; owner decision D-4 (host/expiry).
**State:** BLOCKED — needs approved hardware access.

## Preconditions

- An isolated disposable VFIO guest with exactly one Pascal GPU (sm_61) assigned,
  on approved dedicated hardware, and the pinned CUDA 12.8 Update 1 NVRTC visible
  to the loader. Bare-metal device work is forbidden. Require the GPU plan's
  verified watchdog, switched PDU, restart alerts, and a named owner with window
  and recovery authority before the window opens. A newer toolkit is recorded as
  drift: its run is a baseline observation, not acceptance, and the pin stays
  unresolved until 12.8 Update 1 is available.
  This repository has no hosted minutes; do not touch a shared production host.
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

   Every `rc` must be `0` and each log must contain the exact line the engine
   actually prints. The line is emitted at `src/main.rs:176`
   (`println!("CUDA parity PASS (atol={ATOL}, rtol={RTOL})")`) with `ATOL` and
   `RTOL` both `1e-5f32` (`src/main.rs:89-90`). Rust's `Display` for `f32`
   renders those constants as `0.00001` (positional, not `{:e}` exponent form),
   so the exact expected line is `CUDA parity PASS (atol=0.00001, rtol=0.00001)`
   (inspected from source; corroborated by the recorded 2026-12-24 QA line).
   Confirm it with a literal (not regex) match:

   ```sh
   grep -Fq 'CUDA parity PASS (atol=0.00001, rtol=0.00001)' /tmp/baseline-1.log
   grep -Fq 'CUDA parity PASS (atol=0.00001, rtol=0.00001)' /tmp/baseline-2.log
   ```

3. Prove the fail-closed probe path offline only, never on the host. The forced
   driver-kind mismatch is covered by injected sources in `tests/driver.rs`
   (`resolve_from_rejects_a_forced_mismatch`,
   `enforce_fails_closed_only_when_an_assertion_was_made`). Run:

   ```sh
   cargo test --locked --test driver
   ```

   The forced kind must be rejected with no parity line. Do not run
   `RUSTILIO_CUDA_DRIVER=nvdriver` on a device or the host. The dispatch-free G0
   preflight over doubles has landed (`docs/GPU-PLAN.md` G0; offline matrix
   measured in `docs/qa/2026-12-26-g0-cargo-cell.md`); its offline matrix
   passing is not a device result and not a pass for this sprint's gate.

4. Write `docs/qa/<YYYY-MM-DD>-pascal-proprietary-baseline.md` with:
   - the exact source hash, host, GPU, driver, NVRTC and kernel;
   - the command line and exit status of each run;
   - the parity delta lines;
   - the offline probe reference above (the injected-source tests), not a host
     negative case;
   - evidence labels (measured / inspected / inferred / unverified).

## Acceptance

- Step 2 behaves as specified and logs are retained; the offline probe tests
  above stay green.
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
