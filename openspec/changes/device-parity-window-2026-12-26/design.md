# Design: supervised device lane, ownership ruling, bench surface

> Historical design. The guest executor below was superseded by [owner decision §13](../product-evidence/decisions.md) on 2026-12-29. The current device-qualification spec requires approved bare metal; no guest is a run target. Other safety conditions remain in force.

## Why the envelope needed amending

`docs/GPU-PLAN.md:285-300` and the `device-qualification` spec required every device run to be VFIO-only inside an isolated disposable guest, with bare-metal device work forbidden, on the strength of a safety argument about unattended and power-cycling risk. That requirement is correct for what it guards — qualification gates, model workloads, anything unattended — but it was written without the owner's ruling and it treated an attended, owner-supervised fixture check as if it carried the same risk. The owner ruling of 2026-12-26 settles both halves: the architect directs hardware testing to start when engineering is ready, and the engineering lead (owner role) carries that sequencing. The envelope is therefore amended, not dropped.

## The two run classes

| Class | Envelope | Evidence it may produce | It may never |
| --- | --- | --- | --- |
| Qualification / model workload / any unattended run | Recorded safety approval (host, window, power-cycle authority, watchdog, restart alert) + single-GPU VFIO-only disposable guest + pre-provisioned stock driver; no driver install/load/unload/reset | P5 control results on their own cell; model-parity rows; performance rows | Run bare-metal; run on the dev host; borrow another lane's or cell's evidence |
| Supervised fixture-parity device-lane check | Recorded run-start readiness (watchdog loaded + `/dev/watchdog` present, no model-server ports bound, page-cache mitigation before any build) + stock pre-provisioned driver + attended, owner-supervised, single GPU, no model artifact | Measured parity/fixture results for the named cell and lane; the bench table | Feed a P5 gate row; be called qualification evidence; be cross-credited (D-REV-3); be quoted as performance |

## Readiness record for the 2026-12-26 window (measured)

- GPU enumerated: 1 device on the A16 cell, sm_89, 16 GiB, driver 580.196.07 (`nvidia-smi` for the version), lane = proprietary (`driver=proprietary (proc_version)` from `check-cuda`, which reports the kind only); the exact board identity is in the gitignored window record only (D-REV-1).
- Watchdog: `softdog` module loaded, `/dev/watchdog` node present.
- No model-server ports bound; no LLM process running.
- Page-cache mitigation: `drop_caches` applied before the build cycle (the known transient-corruption class: one rustc SIGSEGV cleared on rebuild).
- LLM stack: OFF for the window.
- Still open, carried, not blocking this class: switched-PDU reachability and restart-counter alerts (recorded in the gitignored window record; owned for the first qualification window).

The full window log lives in the gitignored `infra-info/` tree (D-REV-1); the repo carries only the non-sensitive facts above and the bench rows.

## The measured window

`check-cuda 0` on the build tree (debug profile) printed device identity and 14 fixture parity deltas, every one `max_abs_delta=0.00000000e0`, then `CUDA parity PASS (atol=0.00001, rtol=0.00001)`. Three repeat runs measured 0.18 / 0.19 / 0.18 s wall. `check-cuda 0`'s own fixture loop compared bigram/residual/contextual CPU-vs-CUDA and produced their parity lines and token streams; `run cuda <model>` prints only backend/model/tokens/stop and does no comparison, so no row here cites it. These are parity facts — the fixture set is the stock gate's own fixtures, not a model and not a performance suite — and they are recorded as such in `docs/BENCH.md`. Nothing here is a P5 row.

## Bench surface

`docs/BENCH.md` is the growing, per-cell, per-lane table: one row per measurement (fixture gate, fixture pipelines, and later model parity and transfer rows), the lane and cell named on every row, the command and revision cited, and NOT_RUN rows carrying their named blocker. The nvdriver column exists from this first window and stays NOT_RUN until that lane's pre-provisioned cell runs — the owner's stated goal before the project opens publicly. README links the document under a Benchmarks line; the alpha note block is untouched (release-note integrity).

## Registration

The package registers in `openspec/SPRINTS.md`, `openspec/SHA-PROVENANCE.md` (new-this-wave at creation, pinned at the next audit) and `openspec/INDEX.md`. Task rows are never ticked by this package's commits; the independent post-commit audit owns the ticks.
