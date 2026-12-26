# Execution plan — alternate driver support

This file is the work queue. A sprint brief under `sprints/` is the detailed
runbook; this file is the index and the checked/unchecked truth. Do not check a
box that a command below did not produce.

## How an agent works this plan

Read in this order before changing anything:

1. `docs/research/alternate-driver-support/README.md` — verdict and non-claims.
2. The sprint brief for the sprint you are assigned.
3. `openspec/changes/alternate-driver-support/design.md` — probe contract and
   lane rationale.
4. `specs/cuda-driver-selection/spec.md` and `specs/nvdriver-ci-lane/spec.md` —
   the requirements your work must satisfy.

Rules:

- **No driver install or module load** on a shared host, build-host, or the
  development workstation. Lane work is on a dedicated GPU host or disposable
  VFIO guest (see `04-ci-runner-infra.md`).
- **No support claim without a tested cell.** Hardware parity stays `NOT_RUN`
  until a run produces `CUDA parity PASS` with exit 0 and the evidence bundle
  in `04-ci-runner-infra.md` §7.6.
- **Fail closed.** Never add a CPU fallback to an explicit CUDA path. Never
  weaken, retry, or skip a gate to get green.
- **Run gates at the head you will push.** A green run on an earlier commit is
  stale.
- **Four gates:** writer, independent auditor, lead review, commit. The writer
  is never the only validator. Log a failure in `.guardrails/` before fixing it
  when the bug can recur.
- Mark evidence as inspected / measured / inferred / unverified. Do not turn a
  document into a completion claim.

Local gate (run from the repo root). This branch is main-based (off `origin/main`
`e56141429d717fccb29237f02e6ee4af7dcee616`). Since `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (2026-12-25) a clean clone carries the wiring
`.guardrails/` overlay (`scope.json`, rule files, dispositions) but still has
no `.devgate/` (local untracked clone, PREVENT-SUB-001), no
`.github/workflows/specs.yml`, and no `docs/ci.md`. The gate therefore splits
in two.

(a) Gates that run on this branch:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
# Local rustc 1.97.1 also flags the pre-existing gqa.rs:148 lint; CI 1.100.1 does not.
cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop
cargo build --locked --release --all-features
/home/build-host/.npm-global/bin/openspec validate --all --strict
```

(b) DevGate-only gates — these need the wiring branch `work/native-gates-and-bench`,
or a checkout carrying both `.devgate/` and the wiring `.guardrails/` overlay
(`scope.json`, `secret-allowlist.json`). A bare `.devgate/` without that overlay
scans a different tree and is not evidence. They cannot run here:

```sh
node .devgate/scripts/guardrails-scan.mjs
python3 .devgate/scripts/regression_check.py --all --fail-if-empty
bash .devgate/scripts/secret-scan.sh --repo . --all
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
```

Run (b) on `work/native-gates-and-bench`, or with both `.devgate/` and the
wiring `.guardrails/` overlay present, against the head under review. If
neither is available, record each (b) gate as `NOT_RUN` with the blocker
`wiring .devgate/ and .guardrails/ overlay absent on a main-based branch`.
`NOT_RUN` is not green and must never be reported as a pass.

Note: the `-A` above is only for the pre-existing `needless_range_loop` at
`src/strata_native_index/gqa.rs:148` on local rustc 1.97.1. CI pins 1.100.1,
where it does not fire: run (a) without `-A` there and require zero
warnings. Do not edit the pre-existing code to silence a local-only lint.

## Status

| Sprint | State | Exit gate |
| --- | --- | --- |
| 01 Research and wiring | DONE | All local gates green; OpenSpec 40/40 |
| 02 Proprietary Pascal baseline | BLOCKED — needs approved hardware access | `CUDA parity PASS` on sm_61 under the proprietary driver |
| 03 VFIO nvdriver experiment | BLOCKED on 02 | H1 pass or a documented boundary (both are results) |
| 04 Lane provisioning | BLOCKED on 03 + infra owner | Runner online with only `gpu-nvdriver` |
| 05 First green run and evidence | BLOCKED on 04 | 3 consecutive green runs; evidence bundle |
| 06 Promotion and archive | BLOCKED on 05 + D-5 | Recorded decision; archive ceremony |

**Status update (2026-12-26):** lane-policy maintenance only. The detector
normalizes space/tab runs before matching, the host-mutating runbook is
owner-token-gated, and the nvdriver evidence-harness scripts are tracked.
`cargo test --locked --test driver_lane_policy` passes 4/4 and the shell
harnesses pass `bash -n`. No driver, module, device or service state changed;
Sprints 02–06 remain blocked as shown above.

## Sprint 01 — research and wiring (DONE)

- [x] 1.1 Five research documents plus synthesis under `docs/research/alternate-driver-support/` (52,467 words; each ≥8,000).
- [x] 1.2 `src/driver.rs` probe with injected sources, fail-closed policy, and `Error::Driver`.
- [x] 1.3 Probe wired into `Cuda::new` after the library gate and before `CudaContext::new`; `driver=` in `Cuda::description`.
- [x] 1.4 `tests/driver.rs` (16 tests) and `tests/driver_lane_policy.rs` (4 tests).
- [x] 1.5 Guardrail overlay rules `PREVENT-DRV-001..004`.
- [x] 1.6 OpenSpec package with two capability deltas, requirement IDs (`drv-sel-*`, `drv-lane-*`), source markers, dispositions.
- [x] 1.7 Advisory lane kit: manual-only workflow, image template, validated `infra-info` patch (not applied).
- [x] 1.8 Local gate sweep and independent audit, both green at the head this branch commits (the working tree, not an earlier commit).

Verification (re-run, do not trust this list):

```sh
cargo test --locked --test driver --test driver_lane_policy   # 16 + 4
# DevGate-only: run on work/native-gates-and-bench or with .devgate present;
# otherwise record NOT_RUN with the blocker.
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
# expect: 9/12 covered, 3 dispositioned, 0 unhandled
```

## Sprint 02 — proprietary Pascal baseline (BLOCKED)

Entry: an approved host with a Pascal GPU and CUDA NVRTC ≥12.8; no other workload
disturbed. Do not install anything.

- [ ] 2.1 Record `nvidia-smi`, `/proc/driver/nvidia/version`, `uname -r`, and the NVRTC version.
- [ ] 2.2 Run `cargo run --locked --release --features cuda -- check-cuda 0` and require exit 0 plus `CUDA parity PASS`.
- [ ] 2.3 Run it twice; capture both outputs.
- [ ] 2.4 Prove enforcement: `RUSTILIO_CUDA_DRIVER=nvdriver cargo run ... check-cuda 0` must exit non-zero and must not print the parity line.
- [ ] 2.5 Write `docs/qa/<date>-pascal-proprietary-baseline.md` with the evidence labels and the exact commands.
- [ ] 2.6 If 2.2 fails, stop the track here: a later nvdriver failure cannot be attributed without a valid baseline.

Gate: step 2.2 PASS and step 2.4 FAIL (fail-closed). Artifact: the QA note +
raw logs.

## Sprint 03 — VFIO nvdriver experiment (BLOCKED on 02)

Entry: Sprint 02 green, a disposable VFIO guest on the target card, the
580.178.04 `gp10x.fw` fetched and SHA-verified, nvdriver `1980a84` built for the
guest kernel with `BUILD_BRIDGES=0`.

- [ ] 3.1 Confirm the IOMMU group and that no stock module owns the card.
- [ ] 3.2 Build `nvidia_rs.ko`; record module SHA-256, `modinfo`, `srcversion`.
- [ ] 3.3 Stage `gp10x.fw` under `/lib/firmware/nvidia-rs/580.178.04/` and verify its hash.
- [ ] 3.4 Warm handoff: stock 580 userspace initialises the card, then load `nvidia_rs` with `runtime_engines=1`, `pci_target=<bdf>`, `driver_version=<installed 580>`, `uvm_sysfs_compat=1`.
- [ ] 3.5 Run the same `check-cuda 0`; capture full `dmesg`, RM/UVM statuses, `nvidia-smi -q`, hwmon, module parameters, stdout/stderr, exit status.
- [ ] 3.6 Unload and restore; verify no Oops/Xid/DMAR and a fresh boot restores stock.
- [ ] 3.7 Write `docs/qa/<date>-nvdriver-vfio-<gpu>.md`. Record a pass or the exact boundary; never patch to force a pass.
- [ ] 3.8 If H1 passes, repeat once for reproducibility; if it fails, close the Pascal track on this host until upstream publishes a master-based GP102/GP104 CUDA result.

Stop at the first hang: power-cycle the guest, never the host.

Gate: `CUDA parity PASS` with exit 0 and a clean unload, or a documented
falsification. Artifact: the QA note + evidence bundle.

## Sprint 04 — lane provisioning (BLOCKED on 03)

Entry: Sprint 03 green and an infra owner. Target a dedicated GPU host or a
disposable VFIO VM — never build-host or the development host.

- [ ] 4.1 Review and apply `ops/ci/nvdriver-lane/infra-info.patch` on a branch in `infra-info`; run its hermetic suite.
- [ ] 4.2 Stage the stock 580 userspace and NVRTC 12.8 into `userspace/` and `nvrtc/`; build `localhost/devgate-runner-nvdriver:local`; record the image digest.
- [ ] 4.3 Load the image on the GPU host; install the runner with `DEVGATE_RUNNER_HOST_PREFIX=<host>` and label `gpu-nvdriver` only.
- [ ] 4.4 Verify the host contract: `/dev/nvidia{ctl,0,-uvm}`, both `initstate` files `live`, `nvidia_rs` loaded, no stock modules, no podman socket.
- [ ] 4.5 Trigger `cuda-nvdriver` manually; require the preflight to pass and the gate to run.
- [ ] 4.6 Update `docs/ci.md` and the infra runbook with the host, image digest, and rollback.

Gate: workflow reaches the runner and its preflight passes; no install/load in
CI. Artifact: infra commit, image digest, run URL.

## Sprint 05 — first green run and evidence (BLOCKED on 04)

- [ ] 5.1 Run the workflow three times on the pinned host; require 3/3 exit 0 and the exact parity line.
- [ ] 5.2 Assemble the evidence bundle from `04-ci-runner-infra.md` §7.6 (host, module SHA, userspace version, command, exit, execution flag).
- [ ] 5.3 Record the tested cell in the research index and `docs/qa/`.
- [ ] 5.4 Confirm the negative test (`check-cuda 99`) still fails without a parity line.

Gate: 3/3 green; evidence bundle complete. Artifact: QA note + bundle.

## Sprint 06 — promotion and archive (BLOCKED on 05 + D-5)

- [ ] 6.1 Owner decision D-5: promote the lane to blocking, and on which green run.
- [ ] 6.2 If promoted: add the nightly schedule, make the workflow a required check for `main` only, and set `openspec/gate-config.json` blocking for `nvdriver-ci-lane`.
- [ ] 6.3 Update every support claim to name the tested cell (driver, device, model path).
- [ ] 6.4 Archive ceremony: complete tasks → `openspec archive` → strict validate → traceability → CHANGELOG. Do not archive before 5.1.
- [ ] 6.5 Re-run `spec_traceability.py --require-dispositions`; the three `drv-lane-0{1,3,5}` rows must be removed or re-dispositioned with the new evidence.
