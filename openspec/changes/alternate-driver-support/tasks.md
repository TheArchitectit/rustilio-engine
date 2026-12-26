# Execution plan — alternate driver support

This file is the work queue. A sprint brief under `sprints/` is the detailed
runbook; this file is the index and the checked/unchecked truth. Do not check a
box that a command below did not produce.

## How an agent works this plan

Read in this order before changing anything:

0. [`CLAUDE.md`](../../../CLAUDE.md) — the mandatory nvdriver source gate and
   root agent rules; [`CONTRIBUTING.md`](../../../CONTRIBUTING.md) — the
   contributor entry for the dedicated clone.
1. `docs/research/alternate-driver-support/README.md` — verdict and non-claims.
2. The sprint brief for the sprint you are assigned.
3. `openspec/changes/alternate-driver-support/design.md` — probe contract and
   lane rationale.
4. `specs/cuda-driver-selection/spec.md` and `specs/nvdriver-ci-lane/spec.md` —
   the requirements your work must satisfy.

Rules:

- **No frozen nvdriver SHA.** Every nvdriver task, including review or audit,
  refreshes the dedicated clone at start and records the run-start SHA. Verify a
  prior claim with `--expect <prior-claim-sha>` before relying on it, and run
  `--expect <run-start-sha>` before every qualification, evidence write and
  handoff. Drift invalidates current claims: refresh and repeat the affected
  review or qualification. Exact-SHA citations are historical only
  (`1980a84`, `2294243b`); there is no once-only review exception.
- **Every qualification-class run is single-GPU VFIO-only** in an isolated
  disposable guest on approved dedicated hardware, including the stock baseline
  and lane. Bare-metal qualification runs are forbidden. Require a verified
  watchdog, switched PDU, restart alerts, and a named owner with window and
  recovery authority before opening a qualification window. The supervised
  fixture-parity class below and the supervised driver bring-up window class
  (`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`)
  run attended on the dev host under a run-start readiness record; switched-PDU
  reachability and restart-counter alerts stay open and carried for those
  classes, not their prerequisites. No driver install or module load occurs in
  any class except the supervised driver bring-up window, which is attended,
  owner-authorized, single-device, restores the stock driver at close and may
  never run with a model artifact or feed a P5, performance or model-parity
  row. The alternate-driver contract requires separate user approval and does
  not have it.
- **Three-class device envelope.** A *supervised fixture-parity device-lane
  check* is the device class the envelope permits beyond ordinary runbook terms;
  the supervised stock-lane window recorded in `docs/BENCH.md` is that class and
  is not evidence for any row of this package. A *supervised driver bring-up
  window* is the only class permitted to change the driver (the class that
  measured the nvdriver fixture rows in `docs/BENCH.md`); it is not evidence for
  any row of this package either. Every other device run is a
  *qualification run* — any run feeding a P5 gate row, a model-parity, quality or
  performance claim, every model-workload run and every unattended run — and
  begins only after a recorded safety approval names the approved host, work
  window, power-cycle authority, watchdog, restart alert and the single-GPU
  VFIO-only disposable-guest envelope
  (`openspec/changes/device-parity-window-2026-12-26/specs/device-qualification/spec.md`).
  Sprints 02–05 and the hardware-parity row need qualification runs; the offline
  test rows need no device work at all.
- **No support claim without a tested cell.** Hardware parity stays `NOT_RUN`
  until a run produces `CUDA parity PASS` with exit 0 and the evidence bundle
  in `04-ci-runner-infra.md` Sec.7.6.
- **Fail closed.** Never add a CPU fallback to an explicit CUDA path. Never
  weaken, retry, or skip a gate to get green.
- **Run gates at the head you will push.** A green run on an earlier commit is
  stale.
- **Four gates:** writer, independent auditor, lead review, commit. The writer
  is never the only validator. Log a failure in `.guardrails/` before fixing it
  when the bug can recur.
- Mark evidence as inspected / measured / inferred / unverified. Do not turn a
  document into a completion claim. Publishing an upstream issue or pull request
  always requires explicit user approval.

Local gate (run from the repository root at the head you hand off). The
lead-verified integrated engine revision is
`6c90caa1d2140725a9cfecef1ae25d03c288249f`; that is the static engine base for
this package and its evidence. The nvdriver source identity is separate: it is
refreshed at every task start and recorded as the run-start SHA in evidence,
never folded into the engine base. Its integrated gate overlay tracks
`.guardrails/scope.json`, `openspec/gate-config.json` and
`.guardrails/spec-dispositions.json`. A physical `.devgate/` checkout at the
repository root is the optional local tool that runs the DevGate scripts;
`.devgate/` is never tracked (`.gitignore`, `PREVENT-SUB-001`), and a missing
`secret-allowlist.json` is not a prerequisite. The gate splits in two.

(a) Rust and OpenSpec gates:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop
cargo build --locked --release --all-features
openspec validate --all --strict          # 63/63 at the current head (53/53 when recorded; corrected 2026-12-26)
```

On this host the Rust commands above are now **measured green** under the
current toolchain (Rust 1.101.0), closing the previously unmeasured 1.101.0
engine matrix: `docs/qa/2026-12-26-stable-1101-matrix.md` records the full
gate set of 2026-12-26 (default 44 passed / 0 failed / 0 ignored;
all-features 174 passed / 0 failed / 108 ignored; `--features cuda`
77 passed / 0 failed / 2 ignored; `cuda,local-chat-api --lib` 32 passed /
1 ignored; both recorded clippy forms clean; `cargo fmt --all -- --check`
clean; `cargo build --locked --release --all-features` green). The recorded
cargo cell (`docs/qa/2026-12-26-g0-cargo-cell.md`) remains the 1.100.1
measurement of the same matrix. `openspec validate
--all --strict` passed at the close-out (53/53 at that head; 52 packages
at the original recorded run; corrected 2026-12-26 — "at the current head"
was stale, the count is 63/63 at this head). The
`-A clippy::needless_range_loop` exception covers only the pre-existing
`src/strata_native_index/gqa.rs:148` on rustc 1.97.1; under 1.101.0 the lint
does not fire — measured 2026-12-26 with the strict all-features clippy run
**without** `-A` returning zero warnings, the exact condition this section
asked for, so no re-derived exception and no pre-existing code edit were
needed. On a 1.97.1 host the historical exception and its original
measurement still apply.

(b) DevGate gates — run with a physical `.devgate/` at the repository root:

```sh
node .devgate/scripts/guardrails-scan.mjs
python3 .devgate/scripts/regression_check.py --all --fail-if-empty
bash .devgate/scripts/secret-scan.sh --repo . --all
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
```

The guardrails diff base is `6c90caa` (the static engine base). The `--all` scan has different semantics
from the diff gate, so the old `915/900` counts are a pre-existing baseline, not
a comparable target. At this head the lead review records 8 unresolved scanner
findings, so (b) is not green; record the findings and never report them as a
pass. `NOT_RUN` is not green and must never be reported as a pass.

## Status

| Sprint | State | Exit gate |
| --- | --- | --- |
| 00 Provenance gate | WIRED — no live PASS recorded in this change's committed evidence | A recorded `PASS` line from a live refresh and an `--expect` handoff |
| 01 Research and wiring | DONE on historical green evidence (`828b9cd`); the 1.101.0 engine matrix is measured green (2026-12-26, `docs/qa/2026-12-26-stable-1101-matrix.md`; the recorded 1.100.1 matrix is also green) | Historical Sprint 01 gates green at their recorded head; OpenSpec 63/63 at the current head (53/53 at the recorded close-out; corrected 2026-12-26); the recorded 1.100.1 full matrix is green on this host (`docs/qa/2026-12-26-g0-cargo-cell.md`) and the 1.101.0 full gate set is measured green at the current head |
| 02 Proprietary Pascal baseline | BLOCKED — needs approved hardware access | `CUDA parity PASS` on sm_61 under the proprietary driver in the approved VFIO guest |
| 03 VFIO nvdriver experiment | BLOCKED on G1 PASS, 02 PASS and unapproved alternate contract | H1 PASS, or FAIL at a documented boundary; a boundary is never green |
| 04 Lane provisioning | BLOCKED on 03 + infra owner | Runner online with only `gpu-nvdriver` |
| 05 First green run and evidence | BLOCKED on 04 | 3 consecutive green runs; evidence bundle |
| 06 Promotion and archive | BLOCKED on 05 + D-5 | Recorded decision; archive ceremony |

## Sprint 00 — provenance gate (offline, executable now)

**Owner role:** software provenance maintainer. This is not hardware work and
needs no driver, device or runner; D-4 covers hardware only and does not apply
here. It makes every later claim answerable to the current upstream source
instead of a frozen SHA.

- [ ] 0.1 Add `scripts/check-nvdriver.py`: refresh the dedicated clone by
  fast-forward, `--verify-only` for a non-mutating live identity check, and
  `--expect SHA` for the exact run-start identity (implying verify-only); only
  the canonical URL in code, no pin file. Document the mandatory gate in
  `CLAUDE.md` and the contributor entry in `CONTRIBUTING.md`.
- [ ] 0.2 Exercise the offline paths over disposable synthetic clones with the
  changing suite discovery command
  `python3 -B -m unittest discover -s tests -p 'test_nvdriver*.py'` (refresh,
  drift, dirty, diverged, substituted origin, extra remote and missing source),
  and record the result under `docs/qa/`. A device or runner is never used.
- [ ] 0.3 At every real task start, including review, run the live refresh and
  record the printed `PASS` line and SHA. Verify any prior claim with `--expect`
  before use and confirm the run-start identity with `--expect` before every
  qualification, evidence write and handoff. Drift invalidates the current claim:
  refresh and repeat the affected work; cite exact SHAs as history only.

Status: 0.1's tool and docs and the 0.2 suite exist in this revision, but **no
box is checked**: the live upstream gate has not been recorded here, so the
sprint stays WIRED and unproven, and a passing offline suite is not committed
evidence until its note exists.

## Sprint 01 — research and wiring (DONE on historical green evidence; current-head gate `NOT_RUN`)

- [x] 1.1 Five research documents plus synthesis under `docs/research/alternate-driver-support/` (52,467 words; each ≥8,000).
- [x] 1.2 `src/driver.rs` probe with injected sources, fail-closed policy, and `Error::Driver`.
- [x] 1.3 Probe wired into `Cuda::new` after the library gate and before `CudaContext::new`; `driver=` in `Cuda::description`.
- [x] 1.4 `tests/driver.rs` (16 tests) and `tests/driver_lane_policy.rs` (4 tests).
- [x] 1.5 Guardrail overlay rules `PREVENT-DRV-001..004`.
- [x] 1.6 OpenSpec package with two capability deltas, requirement IDs (`drv-sel-*`, `drv-lane-*`), source markers, dispositions.
- [x] 1.7 Advisory lane kit: manual-only workflow, image template, validated `infra-info` patch (not applied).
- [x] 1.8 Historical Sprint 01 local gate sweep and independent audit, both green at that sprint's recorded head (not a current-head gate claim).

Verification (re-run, do not trust this list):

```sh
# The recorded 1.100.1 matrix is green on this host, and the current 1.101.0
# toolchain re-run is measured green 2026-12-26 (docs/qa/2026-12-26-stable-1101-matrix.md).
cargo test --locked --test driver --test driver_lane_policy   # 16 + 4
# DevGate-only: run with the physical .devgate/ at the repository root; otherwise
# record NOT_RUN with the blocker.
python3 .devgate/scripts/spec_traceability.py --root . --require-dispositions
# the tool, not this list, reports coverage: drv-lane-07 is marker-covered by the
# offline tests; the three NOT_RUN rows carry dispositions.
```

## Sprint 02 — proprietary Pascal baseline (BLOCKED)

Entry: approved dedicated hardware with one Pascal GPU assigned to an isolated
disposable VFIO guest and CUDA NVRTC ≥12.8 in that guest; no other workload
disturbed. The GPU plan's watchdog, PDU, restart-alert, owner and recovery
authority requirements must be met. Do not install anything; no bare-metal device
run.

- [ ] 2.1 Record `nvidia-smi`, `/proc/driver/nvidia/version`, `uname -r`, and the NVRTC version.
- [ ] 2.2 Run `cargo run --locked --release --features cuda -- check-cuda 0` and require exit 0 plus `CUDA parity PASS`.
- [ ] 2.3 Run it twice; capture both outputs.
- [ ] 2.4 Prove the probe fails closed without a host negative run. The forced
  driver-kind mismatch is covered offline by `tests/driver.rs` injected sources
  (`resolve_from_rejects_a_forced_mismatch`,
  `enforce_fails_closed_only_when_an_assertion_was_made`); reference those tests
  and do not run `RUSTILIO_CUDA_DRIVER=nvdriver` on the host. The forced-driver
  negative in the 2026-12-24 NVRTC QA record ran on a bare-metal host outside the
  device envelope: it is retained as labelled out-of-envelope history and is not
  evidence for any fail-closed claim. Under D-REV-2 the injected-source tests are
  permitted doubles for the fail-closed/negative behavior only; they cannot stand
  in for an observed probe fact, so `drv-sel-04` stays `NOT_RUN` for the two
  reasons its closure cell records: the implementation gap (the probe reports
  neither the driver version nor a CUDA runtime version, and there is no per-fact
  `NOT_RUN` report — driver audit item 3) and the missing observed-device-facts
  evidence. A qualification-run fail-closed proof alone would not clear it. The
  dispatch-free G0
  preflight over doubles has landed (`docs/GPU-PLAN.md` G0; the offline matrix is
  measured in `docs/qa/2026-12-26-g0-cargo-cell.md`), but it proves only the
  offline refusal path — it is not an observed probe fact and it is not a
  qualification run, so do not record it as a `drv-sel-04` proof.
- [ ] 2.5 Write `docs/qa/<date>-pascal-proprietary-baseline.md` with the evidence labels and the exact commands.
- [ ] 2.6 If 2.2 fails, stop the track here: a later nvdriver failure cannot be attributed without a valid baseline.

Gate: step 2.2 PASS; the offline fail-closed probe tests above stay green.
Artifact: the QA note + raw logs.

## Sprint 03 — VFIO nvdriver experiment (BLOCKED on 02)

Entry: GPU plan G1 PASS and Sprint 02 PASS, plus the separate alternate-driver
contract approval that is currently absent. Use the same isolated disposable
single-GPU VFIO guest and cell under the GPU plan's safety and recovery
authority. Record the guest kernel, module and stock userspace inventory; fetch
and SHA-verify the approved `gp10x.fw`; refresh and record nvdriver HEAD at task
start. `1980a84` and the historical build or module settings below are research
history, never current commands or requirements: derive any authorized procedure
from the recorded HEAD's own documentation.

- [ ] 3.1 Confirm the IOMMU group and that no stock module owns the card.
- [ ] 3.2 Build `nvidia_rs.ko`; record module SHA-256 and the `modinfo` fields the build emits. Record `srcversion` only if the build emits one, and never treat it as authoritative across builds.
- [ ] 3.3 Stage `gp10x.fw` under `/lib/firmware/nvidia-rs/580.178.04/` and verify its hash.
- [ ] 3.4 Attempt the warm handoff: let the stock 580 userspace initialise the card against the recorded inventory (not presumed to succeed), then load `nvidia_rs` with the parameters the recorded HEAD documents. The historical hypothesis used `runtime_engines=1`, `pci_target=<bdf>`, `driver_version=<installed 580>`, `uvm_sysfs_compat=1`; confirm each against current upstream before loading. If the stock userspace does not initialise, record the inventory and stop.
- [ ] 3.5 Run the same `check-cuda 0`; capture full `dmesg`, RM/UVM statuses, `nvidia-smi -q`, hwmon, module parameters, stdout/stderr, exit status.
- [ ] 3.6 Unload and record state; verify no Oops/Xid/DMAR. Recovery or reboot is the recorded recovery authority's call, not a step here.
- [ ] 3.7 Write `docs/qa/<date>-nvdriver-vfio-<gpu>.md`. Record a pass or the exact boundary; never patch to force a pass.
- [ ] 3.8 If H1 passes, repeat once for reproducibility; if it fails, close the Pascal track on this host until upstream publishes a master-based GP102/GP104 CUDA result.

Stop on the first error or hang: it is a FAIL, not a pass at a boundary. Preserve
the evidence and return control to the recorded recovery authority; this plan
sets no power-cycle or restart step.

Gate: `CUDA parity PASS` with exit 0 and a clean unload; any documented boundary
is FAIL, never green. Artifact: the QA note + evidence bundle.

## Sprint 04 — lane provisioning (BLOCKED on 03)

Entry: Sprint 03 PASS and an infra owner. All lane device execution stays in an
isolated disposable VFIO guest with exactly one assigned GPU on approved
dedicated hardware, under the GPU plan's safety and recovery authority. Never use
bare metal, a CI host without the specifically assigned GPU, or a development or
shared host.

- [ ] 4.1 Review and apply `infra-info/ops/ci/nvdriver-lane/infra-info.patch` (the local drop copy; the external `infra-info` checkout is the primary store) on a branch in `infra-info`; run its hermetic suite.
- [ ] 4.2 Stage the stock 580 userspace and NVRTC 12.8 into `userspace/` and `nvrtc/`; build `localhost/devgate-runner-nvdriver:local`; record the image digest.
- [ ] 4.3 Load the image in the approved VFIO guest; install the runner there with `DEVGATE_RUNNER_HOST_PREFIX=<host>` and label `gpu-nvdriver` only.
- [ ] 4.4 Verify the guest contract: `/dev/nvidia{ctl,0,-uvm}`, both `initstate` files `live`, `nvidia_rs` loaded, no stock modules, no podman socket.
- [ ] 4.5 Only after the separately reviewed workflow enablement and required approvals, trigger `cuda-nvdriver` manually in the VFIO lane; require the preflight to pass and the gate to run.
- [ ] 4.6 Update `docs/ci.md` and the infra runbook with the host, image digest, and rollback.

Gate: workflow reaches the runner and its preflight passes; no install/load in
CI. Artifact: infra commit, image digest, run URL.

## Sprint 05 — first green run and evidence (BLOCKED on 04)

- [ ] 5.1 Run the workflow three times on the provisioned host; require 3/3 exit 0 and the exact parity line.
- [ ] 5.2 Assemble the evidence bundle from `04-ci-runner-infra.md` Sec.7.6 (host, module SHA, userspace version, command, exit, execution flag). Record the static engine base `6c90caa` separately from the nvdriver run-start SHA; the two identities are distinct and neither stands in for the other.
- [ ] 5.3 Record the tested cell in the research index and `docs/qa/`.
- [ ] 5.4 Confirm the recorded offline negative case (a forced driver-kind
  mismatch through injected sources — permitted test doubles under D-REV-2) still
  fails without a parity line. Do not run a negative case on a device or the lane
  host.

Gate: 3/3 green; evidence bundle complete. Artifact: QA note + bundle.

## Sprint 06 — promotion and archive (BLOCKED on 05 + D-5)

- [ ] 6.1 Owner decision D-5: promote the lane to blocking, and on which green run.
- [ ] 6.2 If promoted: add the nightly schedule, make the workflow a required check for `main` only, and set `openspec/gate-config.json` blocking for `nvdriver-ci-lane`.
- [ ] 6.3 Update every support claim to name the tested cell (driver, device, model path).
- [ ] 6.4 Archive ceremony: complete tasks → `openspec archive` → strict validate → traceability → CHANGELOG. Do not archive before 5.1.
- [ ] 6.5 Re-run `spec_traceability.py --require-dispositions`; the three `drv-lane-0{1,3,5}` rows must be removed or re-dispositioned with the new evidence.

## Dated corrections

- 2026-12-26 — the "53/53 at the current head" validation claims in this file
  (the gate list, the close-out sentence and the status table), in
  `sprint-plan.md`'s route row and in `sprints/01-research-and-wiring.md`'s
  gate list were true at their recorded close-out and stale as current-head
  claims. `openspec validate --all --strict` reports 63/63 at this head in two
  steps: five delta-bearing packages landed since the 53-package close-out
  (`cuda-loader-interposer-bound`, `driver-offline-preflight`,
  `nvrtc-pin-first-only`, `orev-ruling-bindings`,
  `device-parity-window-2026-12-26`), taking the suite to 58 passed / 4
  failed; then the four packages that carry no spec delta of their own
  (`external-audit-wave3-corrections`, `external-audit-wave4-remediation`,
  `review-wave2-corrections`, `external-pr4-integration`) gained the
  validator's `skip_specs: true` remedy and closed that 4 to zero.
  `external-audit-wave3-corrections`' added gate-integrity scenario lives in
  the `product-evidence` spec package, not in its own specs directory (its
  proposal.md and traceability.md record exactly that). The historical numbers (53/53 at the
  close-out, 52 packages at the original recorded run, the 58/4 pre-fix
  intermediate) stay as the record of those runs; every current-head claim is
  corrected inline to 63/63.
- 2026-12-26 (nvdriver-lane package re-derivation) — drv-lane-02's closure state
  dropped `DONE` → `PARTIAL` in `specs/nvdriver-ci-lane/spec.md`: the
  verification cell already disclosed that `tests/driver_lane_policy.rs` never
  scans the inert relocated template and that the missing-prerequisite `NOT_RUN`
  half is neither asserted nor implemented, so `DONE` overclaimed. "no
  in-envelope device run" became "no qualification run" in `traceability.md`
  (per the three-class envelope in the rules above; the supervised stock-lane
  window and the supervised nvdriver bring-up window in `docs/BENCH.md` are the
  two narrower classes and not evidence here). The three
  stale "dispatch-free G0 preflight … planned / does not exist yet" passages —
  task 2.4 here, `design.md`, and `sprints/02-proprietary-baseline.md` — now
  record the landed preflight and its measured offline matrix, while keeping
  `drv-sel-04` `NOT_RUN` (offline doubles are not an observed probe fact). The
  traceability evidence-state labels were re-aligned with the closure tables
  (drv-sel-01/-02/-05/-06 `WIRED` with the unasserted-scenario remainder named).
  The post-commit audit of `f84ac4d` found that re-alignment incomplete; this
  follow-up corrects it: drv-lane-02, drv-lane-04 and drv-lane-06 carry `WIRED`,
  not `EXERCISED` (all closure `PARTIAL`, scenarios unasserted); the drv-lane-04
  and drv-lane-06 closure cells were `DONE` on narrow checks that never assert
  their scenarios and are now `PARTIAL`; and the drv-sel-03 "green in the
  offline matrix" clause was wrong — that `#[cfg(not(feature = "cuda"))]` test
  is never compiled by the `--features cuda` matrix — so the row now cites the
  measured default-feature cell
  `docs/qa/2026-12-26-default-feature-cli-cell.md`. The same commit also
  rewrote the qualification-only envelope bullet above and task 2.4's
  `drv-sel-04` blocker text. The post-commit audit of `9b3367c` then found the
  note incomplete (it omitted the drv-lane-06 label change and the two rewrites
  just named) and the drv-lane-04 description wrong (the check reads two files
  at a main-based head, not three, and accepts four qualifier tokens); this
  follow-up carries the corrections, adds the D-REV-2 carve-out to the label
  vocabulary (doubles are exercised surface, never evidence), and drops the
  stale "builds paused (page-cache investigation)" clause from the closure
  cells (the cargo-evidence pause ended 2026-12-26, measured). No task box was
  ticked; the post-commit audit owns every tick.
