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
| Source revision (build tree) | `cb2b673` — the binary the first window's rows were measured with. Later commits changed no compiled source at the time of that window's record; the rows say which binary measured them | inspected |
| Re-measure revision (stock fixture row) | `05b6a12` — the binary was rebuilt from this head's sources (`cargo build --features cuda --bin rustilio-engine`, `BUILD EXIT: 0`) and the stock `check-cuda 0` cell was re-run three times: all deltas `0.00000000e0`, 0.43 s cold / 0.19 s / 0.19 s wall | measured |
| Build | `cargo build --features cuda --tests`, debug profile | measured (cargo) |
| GPU | A16 cell, sm_89, 16 GiB | measured (`check-cuda`; exact board identity in the gitignored window record) |
| Driver (stock lane) | 580.196.07, kind = proprietary | measured (`nvidia-smi` for the version; `check-cuda` reports the kind only, `driver=proprietary (proc_version)`) |
| NVRTC toolkit | 12.4 (system) and 13.1 (second toolkit present) | measured (`check-cuda`; `ldconfig -p`) |
| CUDA runtime version | NOT_RUN — the engine reads no CUDA runtime version (drv-sel-04); the field is recorded as absent, not defaulted | inspected |
| Host class | dev host, attended, owner-supervised; the stock rows under the supervised fixture-parity class and the nvdriver fixture row under the supervised driver bring-up window | inspected (window records) |
| Engine build toolchain | the recorded fixture rows were built with Rust `1.100.1` (cargo at that head); the nvdriver module measured above was built with Rust `1.101.0` (the module needs it — 1.100.0/1.100.1 kill rustc on the crate) | measured (`rustc --version` in each record; `docs/qa/2026-12-26-nvdriver-module-build-attempt.md`) |

Idle reading after the window (`nvidia-smi`, measured): SM and graphics clocks
at their idle floor, low-wattage draw well inside the board power limit, stable
idle temperature. The exact clock, power, limit and temperature values are in
the gitignored window record, because the specific power limit and maximum SM
clock are board fingerprints (D-REV-1). Fixture runs are too short to be
clock-stable and are not performance rows.

## Fixture gate — `check-cuda 0`

The stock fixture gate: one primary CUDA context, matvec over resident FP32
weights, activation pipelines, and the bigram/residual/contextual prepared-logit
fixtures, each compared against an independent CPU reference at
atol = rtol = 1e-5.

| Cell | Lane | Result | deltas | wall | Evidence |
| --- | --- | --- | --- | --- | --- |
| A16 | stock | **PASS** | 14 fixture results, all `max_abs_delta=0.00000000e0` | 0.18 s / 0.19 s / 0.18 s (3 runs); re-measured at `05b6a12` 0.43 s / 0.19 s / 0.19 s, same PASS | measured |
| A16 | nvdriver | **PASS** | 14 fixture results, all `max_abs_delta=0.00000000e0`; `driver=nvdriver (proc_version)` | 2.72 s cold / 0.16 s / 0.16 s (3 runs, binary built from `05b6a12`) | measured (supervised driver bring-up window; identity and timings in `docs/BENCH.md` itself and the gitignored `infra-info/` window record; the build attempt is `docs/qa/2026-12-26-nvdriver-module-build-attempt.md`) |

## Prepared-logit fixtures — inside `check-cuda 0`

The bigram/residual/contextual generation fixtures are compared CPU-vs-CUDA by
`check-cuda 0` itself (its fixture loop prints the per-fixture parity line and
generation). `run cuda <model>` prints only `backend=… model=… tokens=… stop=…`
and does no comparison, so it is not the source of any parity row here.

| Cell | Lane | Fixture | Parity vs CPU reference | Tokens | Evidence |
| --- | --- | --- | --- | --- | --- |
| A16 | stock | bigram | `max_abs_delta=0.00000000e0` | `[1, 2]` stop Eos | measured (`check-cuda 0`) |
| A16 | stock | residual | `max_abs_delta=0.00000000e0` | `[2, 1]` stop Eos | measured (`check-cuda 0`) |
| A16 | stock | contextual (3 prompts) | `max_abs_delta=0.00000000e0` each | `[1]`, `[2]`, `[1]` stop Eos | measured (`check-cuda 0`) |
| A16 | nvdriver | bigram / residual / contextual | `max_abs_delta=0.00000000e0` each | `[1, 2]`, `[2, 1]`, `[1]`, `[2]`, `[1]` stop Eos | measured (`check-cuda 0`) |

Scope note: these are the stock gate's own fixtures — small, deterministic and
byte-exact — so their deltas measure correctness, not speed. No throughput or
latency claim is made from them.

## NVRTC compile-success — real toolkit

The preflight compile-success paths against real `libnvrtc` (D-REV-2: doubles may
not stand in for success). Run: `cargo test --features cuda --test
preflight_bin_test -- --ignored` with `RUSTILIO_NVRTC_FIXTURE` set.

| Cell | Lane | Test | Toolkit fixture | Result | Evidence |
| --- | --- | --- | --- | --- | --- |
| A16 | stock | real_pin_compiles_to_pinned_selection | libnvrtc 12.4.127 | PASS | measured |
| A16 | stock | real_pin_compiles_to_pinned_selection | libnvrtc 13.1.115 | PASS | measured |
| A16 | stock | real_discovery_compiles_to_discovered_selection | libnvrtc 13.1.115 | PASS | measured |
| A16 | stock | real_discovery_compiles_to_discovered_selection | libnvrtc 12.4.127 | FAIL — discovery selects the 13.1 toolkit on this host, so the 12.4 fixture cannot satisfy it (the test's own fail-closed guard) | measured |
| A16 | nvdriver | both | — | NOT_RUN — the NVRTC paths were not run in the bring-up window (the window exercised the fixture gate only); owner `rustilio maintainers`, expiry `2027-01-25` (D-4) — they need the lane's pre-provisioned host (`openspec/changes/nvdriver-cell-provisioning`) | — |

## Model parity and transfer — the next rows

| Cell | Lane | Measurement | Status |
| --- | --- | --- | --- |
| A16 | stock | Real-model prefill/decode parity vs CPU reference (declared tolerance in the parity ledger) | NOT_RUN — needs an owned model artifact under a qualification envelope |
| A16 | stock | Host↔device transfer bytes, counts, achieved bandwidth, run-to-run variance | NOT_RUN — same |
| A16 | nvdriver | Every measurement above | NOT_RUN — needs an owned model artifact under a qualification envelope (never inside a bring-up window), and the lane's pre-provisioned host for CI (the named resume goal; `openspec/changes/nvdriver-cell-provisioning`, owner `rustilio maintainers`, expiry `2027-01-25` — D-4 settled 2026-12-26) |

## How a row is added

1. Run under the envelope its class requires (`docs/GPU-PLAN.md`;
   `openspec/changes/device-parity-window-2026-12-26`: supervised fixture
   checks, supervised driver bring-up windows and qualification runs are
   different classes).
2. Record identity, command, revision and the verbatim result line.
3. Add one row per measurement, lane and cell named, evidence class stated.
4. A row that could not run is added as NOT_RUN with its blocker — never
   omitted, never filled from the other lane.

## Window log

- **2026-12-26 (build tree `cb2b673`)** — first
  supervised fixture-parity window recorded in this document: stock fixture gate
  PASS and the prepared-logit fixtures on A16/stock, plus the NVRTC
  compile-success paths; nvdriver NOT_RUN. The tracked 2026-12-24
  out-of-envelope history record (`docs/qa/2026-12-24-cuda-device-parity.md`) is
  not displaced by this and supports no acceptance claim. Run details:
  `openspec/changes/device-parity-window-2026-12-26/`.
- **2026-12-26 (build tree `05b6a12`)** — the stock fixture gate re-run three
  times on the same cell with the binary rebuilt from this head's sources
  (parity unchanged), then the first supervised driver bring-up window on this
  cell: nvdriver's `nvidia_rs.ko` built on the latest stable Rust (1.101.0) and
  installed, the GPU taken over, the same binary's fixture gate PASS three times
  on the nvdriver lane (2.72 s cold / 0.16 s / 0.16 s, all deltas zero,
  `driver=nvdriver (proc_version)`), and the stock driver restored and recorded
  at close (`driver=proprietary (proc_version)` on the restored lane). Window
  detail is in the gitignored record;
  `docs/qa/2026-12-26-nvdriver-module-build-attempt.md` carries the build
  attempt and the Ada firmware finding.
- **2026-12-26 (second supervised driver bring-up window; module srcversion
  `853B3AF9D77157D9C292230`)** — re-verification after the host's power-event
  return to stock: the takeover re-established on the same 1.101.0-built module,
  two additional transition failure modes root-caused (the stale-node
  `char-major-195-*` autoload vector and the sticky procfs skip; both recorded
  in `docs/qa/2026-12-26-nvdriver-takeover-reverify.md`), the same unchanged
  `05b6a12` fixture binary PASS 3/3 on the nvdriver lane **with both bridges
  resident** (0.16 s / 0.15 s warm, every parity delta `0.00000000e0`,
  `driver=nvdriver (proc_version)`), and the first non-fixture compute evidence
  on this cell — a custom CUDA `sm_89` vector-add binary, 1,048,576 lanes with
  exact host verification, PASS 4/4. The lane was deliberately left on
  nvidia_rs at close (trial `AUTOLOAD=0` unchanged, stock returns at boot);
  the nvidia-vs-nvdriver bench pair identity lines are unchanged from the first
  window. Run detail in the gitignored window record.
