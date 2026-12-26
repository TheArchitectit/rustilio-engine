# Proposal: device-parity-window-2026-12-26

## Why

The owner directive for this project is to run hardware tests continuously as we write — "we need to be doing hardware teste as we write this to A know it works and B to publish it in repo" — and to publish bench documentation comparing the stock nvidia driver against nvdriver as we go. The device lane has real, measured results ready to record: a full stock fixture-gate parity PASS on the 16 GiB Ada product-qualification cell under the proprietary driver lane, plus the prepared-logit fixtures (bigram/residual/contextual) matching their CPU references exactly inside `check-cuda 0`. The tracked 2026-12-24 out-of-envelope parity history is not displaced; what is missing is a governed record under the run classes and a bench surface, and the only document that governs device execution (`docs/GPU-PLAN.md` and the `device-qualification` spec) forbids every bare-metal run without distinguishing an attended fixture-parity check from a qualification or model-workload run — a rule written without the owner's ruling (2026-12-26: "bro your owner so when your ready you start hardware testing").

## What Changes

- **Envelope amendment** (`specs/device-qualification/spec.md`, MODIFIED): split device execution into three classes. Qualification/model-workload/unattended runs keep the full envelope (recorded safety approval, single-GPU VFIO-only disposable guest, stock pre-provisioned driver, no driver install/load/reset). Supervised fixture-parity device-lane checks — attended, owner-supervised, stock driver, no model artifact, no performance claim — may run on the dev host under a recorded readiness record, labelled measured, cell and lane named, never P5 evidence, never cross-credited (D-REV-3). Supervised driver bring-up windows — attended, owner-authorized, single device, named lane/module identity/rollback path, bounded foreground timeouts, restore on close — are the only class permitted to change the driver in use (added 2026-12-26 under the owner's hardware-process direction, which includes the nvdriver lane).
- **Record the measured window**: the 2026-12-26 stock fixture-gate parity run and the three fixture pipelines, verbatim, with device identity (A16 cell, sm_89, 16 GiB, driver 580.196.07 proprietary — the version from `nvidia-smi`, the kind from `check-cuda` — nvrtc 12.4; exact board identity only in the gitignored window record), the run-start readiness record and the page-cache mitigation. Labelled measured; cell named; nvdriver lane NOT_RUN.
- **`docs/BENCH.md`**: the per-cell, per-lane bench table the owner asked for — stock nvidia rows measured, nvdriver rows NOT_RUN with their blocker, no cross-credit, fixture-level results clearly scoped as parity not performance. README links it.
- **Timed repeats as we go**: wall-clock and deltas for repeat runs recorded in BENCH.md each window, so the document grows with the project instead of being written once.

## Impact

- Affected specs: `device-qualification` (one MODIFIED requirement; no new requirement ids).
- Affected cells/lanes: 16 GiB Ada product-qualification cell / proprietary lane gets its first governed bench rows; nvdriver lane stays NOT_RUN (its cell is not provisioned — the named resume goal).
- No claim about the nvdriver lane, model parity or performance is made or implied by this package.
