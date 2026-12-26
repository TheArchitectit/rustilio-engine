# Benchmarks

Every row names its **cell** and **driver lane**. The two lanes are never
cross-credited (D-REV-3): a result in one lane is not evidence for the other, and
a comparison is never assembled from different cells. Rows are added as windows
run; see `openspec/changes/device-parity-window-2026-12-26/` for this window's
record and `docs/GPU-PLAN.md` for the hardware envelope each run class obeys.

Cells: **A16** = the 16 GiB Ada product-qualification cell. Lanes: **stock** =
the vendor's proprietary kernel driver; **nvdriver** = the NVIDIA open kernel
module driver.

Evidence classes follow the repo rule: **measured** (a command ran and this is
its output), **inspected** (read from an artifact), **inferred**, **unverified**.
A gate result is PASS, FAIL or NOT_RUN only.

## Revision and environment of the current rows

| Field | Value | Evidence |
| --- | --- | --- |
| Source revision | `3b52a00` (release v0.1.0-alpha.10) | inspected (`git log -1`) |
| Build | `cargo build --features cuda --tests`, debug profile | measured (cargo) |
| GPU | NVIDIA GeForce RTX 4080 SUPER, 16376 MiB, sm_89 | measured (`nvidia-smi`, `check-cuda`) |
| Driver (stock lane) | 580.196.07, kind = proprietary | measured (`nvidia-smi`; `driver=proprietary (proc_version)`) |
| NVRTC | 12.4 | measured (`check-cuda`) |
| Host class | dev host, attended, owner-supervised fixture-parity class | inspected (window record) |

Idle clocks 2625 MHz (max 3135), power 54.06 W / 320.00 W limit, 38 °C —
recorded so fixture rows carry their clock/power context; fixture runs are too
short to be clock-stable and are not performance rows.

## Fixture gate — `check-cuda 0`

The stock fixture gate: one primary CUDA context, matvec over resident FP32
weights, activation pipelines, and the bigram/residual/contextual prepared-logit
fixtures, each compared against an independent CPU reference at
atol = rtol = 1e-5.

| Cell | Lane | Result | deltas | wall | Evidence |
| --- | --- | --- | --- | --- | --- |
| A16 | stock | **PASS** | 14 fixture results, all `max_abs_delta=0.00000000e0` | 0.18 s / 0.19 s / 0.18 s (3 runs) | measured |
| A16 | nvdriver | **NOT_RUN** | — | — | blocker: no pre-provisioned nvdriver cell yet |

## Fixture pipelines — `run cuda <model>`

| Cell | Lane | Model | Parity vs CPU reference | Tokens | Evidence |
| --- | --- | --- | --- | --- | --- |
| A16 | stock | bigram | `max_abs_delta=0.00000000e0` | `[1, 2]` stop Eos | measured |
| A16 | stock | residual | `max_abs_delta=0.00000000e0` | `[2, 1]` stop Eos | measured |
| A16 | stock | contextual | `max_abs_delta=0.00000000e0` (all three prompts) | `[1]`, `[2]`, `[1]` stop Eos | measured |
| A16 | nvdriver | bigram / residual / contextual | — | — | NOT_RUN, same blocker |

Scope note: these are the stock gate's own fixtures — small, deterministic and
byte-exact — so their deltas measure correctness, not speed. No throughput or
latency claim is made from them.

## Model parity and transfer — the next rows

| Cell | Lane | Measurement | Status |
| --- | --- | --- | --- |
| A16 | stock | Real-model prefill/decode parity vs CPU reference (declared tolerance in the parity ledger) | NOT_RUN — needs an owned model artifact under a qualification envelope |
| A16 | stock | Host↔device transfer bytes, counts, achieved bandwidth, run-to-run variance | NOT_RUN — same |
| A16 | nvdriver | Every measurement above | NOT_RUN — no pre-provisioned nvdriver cell yet (the named resume goal) |

## How a row is added

1. Run under the envelope its class requires (`docs/GPU-PLAN.md`; supervised
   fixture checks and qualification runs are different classes).
2. Record identity, command, revision and the verbatim result line.
3. Add one row per measurement, lane and cell named, evidence class stated.
4. A row that could not run is added as NOT_RUN with its blocker — never
   omitted, never filled from the other lane.

## Window log

- **2026-12-26 (v0.1.0-alpha.10)** — first recorded device window: stock fixture
  gate PASS and the three fixture pipelines on A16/stock; nvdriver NOT_RUN. Run
  details: `openspec/changes/device-parity-window-2026-12-26/`.
