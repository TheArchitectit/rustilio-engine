# P3.1a - declared benchmark cell matrix and H-DD routing

**Status:** P3.1a working record; documentation only. Every cell below is
**declared** before any run; none has a result. The `result` column is a
`NOT_RUN` **disposition**, never an evidence class. No model was read, loaded or
run.
**Binds:** [`measurement-contract.md`](measurement-contract.md),
[`cell-key-schema.md`](cell-key-schema.md),
[`manifest-template.md`](manifest-template.md).
**Requirements:** product-measurement-01, -06, -07, -09, -10.

A cell names model, quant label, graph, context, feature state, page state and
quality gate. Where a numeric value does not exist yet it is
`BLOCKED: architect input` or a `BLOCKED` absolute floor, never invented. No cell
rests on an undigested row (M-10..M-12).

## 1. Cell inventory

All cells use `slot_batch: single` (batch 1, one slot) and the feature-state
defaults `speculation: none`, `kv_type: default`, `tier_policy: full-resident`
unless a row says otherwise. `quant_label` is the declared `general.file_type`
plus filename label; tensor-level layout is `unverified` until P1.1.

| Cell | Model row | Quant label (declared) | Graph | Context | Page state | Backend / device class | H-DD route | Role |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q4-8K-COLD` | M-01 | Qwen4-35B-A3B base, declared file type + filename | `qwen4exp` | 8,192 | cold | `gpu-16gib-ada-product` | H-DD-01, -02, -03, -05, -06, -07 | P6.1 daily |
| `Q4-8K-WARM` | M-01 | same | `qwen4exp` | 8,192 | warm | `gpu-16gib-ada-product` | H-DD-01, -02, -03 | P6.1 daily (warm repeat) |
| `Q4-32K-COLD` | M-01 | same | `qwen4exp` | 32,768 | cold | `gpu-16gib-ada-product` | H-DD-02, -03 | P6.1 daily long context |
| `Q4-32K-WARM` | M-01 | same | `qwen4exp` | 32,768 | warm | `gpu-16gib-ada-product` | H-DD-02, -03 | P6.1 daily long context (warm) |
| `Q4-SUSTAIN-60M` | M-01 | same | `qwen4exp` | 8,192 | warm | `gpu-16gib-ada-product` | H-DD-08 | P6.1 sustained |
| `Q4-CANCEL-ISO` | M-01 | same | `qwen4exp` | 8,192 | warm | `gpu-16gib-ada-product` | H-DD-09 | P6.1 cancellation/isolation |
| `Q4-FEAS-P10` | M-01 | same | `qwen4exp` | 8,192 | warm | `gpu-16gib-ada-product` | H-DD-04 (feasibility only) | Early feasibility; never a daily target |
| `MUSE-4K-COLD` | M-06 | Muse 1.5 30B variant 4, declared file type + filename | `muse-glimmer` | 4,096 | cold | `gpu-16gib-ada-product` | H-DD-11 (P6.2a) | Second graph; not a P6.1 cell |
| `MUSE-4K-WARM` | M-06 | same | `muse-glimmer` | 4,096 | warm | `gpu-16gib-ada-product` | H-DD-11 (P6.2a) | Second graph (warm) |
| `MUSE-SUSTAIN-30M` | M-06 | same | `muse-glimmer` | 4,096 | warm | `gpu-16gib-ada-product` | H-DD-11 (P6.2a) | Second graph sustaining |
| `MUSE-ISO` | M-06 | same | `muse-glimmer` | 4,096 | warm | `gpu-16gib-ada-product` | H-DD-11 (P6.2a) | Second graph isolation |
| `CAL-4K` | M-13 | Qwen3.8 2B Q6_K | `qwen35` | 4,096 | cold | `gpu-16gib-ada-product` (runtime); reference `cpu-oracle` | WC-03 / P5.1b parity | Calibration correctness; no throughput target |
| `BEYOND-4K-RA-ON` | M-14 | Flash-Next set A, declared mixed type 28 | `qwen4exp` | 4,096 | cold | `gpu-16gib-ada-product` | H-DD-10 (P6.2b) | Beyond memory; `read_ahead: on` |
| `BEYOND-4K-RA-OFF` | M-14 | same | `qwen4exp` | 4,096 | cold | `gpu-16gib-ada-product` | H-DD-10 (P6.2b) | Beyond memory; `read_ahead: off` |
| `BEYOND-OVERCOMMIT-REJECT` | M-14 | same | `qwen4exp` | 4,096 | cold | `gpu-16gib-ada-product` | H-DD-10 (P6.2b) | Reject case: over-budget fails **before** allocation; not a performance cell |

## 2. Cell contract (declared before data)

The `result` column is a disposition. A quality gate that needs an unavailable
independent reference stays `NOT_RUN`, never `PASS`.

| Cell | Quality gate (row) | Quality reference availability | Baseline | Target (predeclared) | Min samples | Stop rule | Result |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `Q4-8K-COLD` | WC-01 | `NOT_RUN` - no independent same-artifact reference recorded | Same-cell Qwen4 baseline: **none yet**; daily floor `BLOCKED` | H-DD-01 fit (`<= 15.0 GiB` peak, `<= 52 GiB` RSS, plan `+/-5%`); H-DD-02 prefill `>= 150 tok/s` median; H-DD-03 TTFT p95 `<= 60 s`; daily decode floor `BLOCKED` | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `Q4-8K-WARM` | WC-01 | `NOT_RUN` | Same as cold cell | H-DD-01, -02, -03 as above (warm repeat) | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `Q4-32K-COLD` | WC-01 | `NOT_RUN` | Same-cell Qwen4 baseline: **none yet**; daily floor `BLOCKED` | H-DD-02 prefill `>= 60 tok/s` median; H-DD-03 TTFT p95 `<= 540 s` | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `Q4-32K-WARM` | WC-01 | `NOT_RUN` | Same as cold 32k cell | H-DD-02, -03 as above (warm repeat) | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `Q4-SUSTAIN-60M` | WC-01 | `NOT_RUN` | Cell's own first-run state | H-DD-08: 60 min, 200 sequential requests, zero failed, RSS growth `<= 2%`, no undeclared fd/thread growth | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `Q4-CANCEL-ISO` | WC-01 | `NOT_RUN` | Cell's own first-run state | H-DD-09: p95 cancel-to-stop `<= 1 s`; no cross-session state/output leak in an interleaved pair | `BLOCKED: architect input` | `cancelled` recorded; excluded from decode posting | `NOT_RUN` |
| `Q4-FEAS-P10` | WC-01 | `NOT_RUN` | Cell's own first-run state | H-DD-04: median `>= 12 tok/s`, p10 `>= 9 tok/s`; **feasibility hypothesis only, never the daily target** | `>= 20` (H-DD-04 names it) | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `MUSE-4K-COLD` | WC-02 | `NOT_RUN` - reference support unverified | Same-cell Muse baseline: **none yet**; numeric floor `BLOCKED` | H-DD-11 parity at 4k (exact tokens/stops/EOS); descriptive prefill/TTFT/decode; numeric throughput `BLOCKED` | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `MUSE-4K-WARM` | WC-02 | `NOT_RUN` | Same as cold cell | H-DD-11 parity (warm repeat); descriptive speed | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `MUSE-SUSTAIN-30M` | WC-02 | `NOT_RUN` | Cell's own first-run state | H-DD-11: 30 min sustaining, zero failed requests | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `MUSE-ISO` | WC-02 | `NOT_RUN` | Cell's own first-run state | H-DD-11: zero cross-session state/output leak in an interleaved pair | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `CAL-4K` | WC-03 | Reference recorded (independent CPU reference); runtime path absent | Reference-side observations exist (P0.1b Sec. 3.1); not a runtime baseline | WC-03 parity at 4k (exact tokens/stops/EOS; logits tolerance; task 6/6; tool 20/20 where applicable); **no throughput target** | `BLOCKED: architect input` | eos required on EOS fixtures; token-cap is FAIL | `NOT_RUN` (engine side; WC-03 gate `FAIL` recorded in P0.1b) |
| `BEYOND-4K-RA-ON` | WC-04 | `NOT_RUN` - reference support unverified | Same-cell baseline: **none yet** | H-DD-10: completes under a declared plan; read-ahead on/off paired samples; no silent precision change; numeric latency `BLOCKED` | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `BEYOND-4K-RA-OFF` | WC-04 | `NOT_RUN` | Same as RA-ON pair | H-DD-10 as above (paired off sample) | `BLOCKED: architect input` | eos/stop-sequence eligible; token-cap excluded | `NOT_RUN` |
| `BEYOND-OVERCOMMIT-REJECT` | WC-04 | `NOT_RUN` | Not applicable (negative path) | H-DD-10: an over-budget request fails **before** allocation | `BLOCKED: architect input` | Reject outcome recorded; no decode posting | `NOT_RUN` |

Note on `CAL-4K`: WC-03's first run (P0.1b, decisions.md Sec. 7) recorded the
CPU reference side and the runtime's inability to load M-13. That is the
measurement program's prior evidence, not a P3.1a result and not a benchmark cell
result; this contract only declares the cell.

## 3. H-DD routing (which cells a yardstick may cite)

| H-DD | Yardstick (as ratified, D-LI-01) | Routed cells | Gate |
| --- | --- | --- | --- |
| H-DD-01 | 8k prefill + 512 decode; GPU peak `<= 15.0 GiB`; RSS `<= 52 GiB`; plan `+/-5%` | `Q4-8K-COLD`, `Q4-8K-WARM` | P6.1 daily |
| H-DD-02 | Prefill `>= 150 tok/s` median at 8k; `>= 60 tok/s` at 32k | `Q4-8K-*`, `Q4-32K-*` | P6.1 daily |
| H-DD-03 | TTFT p95 `<= 60 s` at 8k; `<= 540 s` at 32k | `Q4-8K-*`, `Q4-32K-*` | P6.1 daily |
| H-DD-04 | `>= 12 tok/s` median; p10 `>= 9 tok/s` over `>= 20` samples | `Q4-FEAS-P10` | Early feasibility only; never the daily target |
| H-DD-05 | 100% exact tokens/stops/EOS vs independent reference; logits/task/tool separate | `Q4-8K-COLD` (quality block) | P6.1 parity |
| H-DD-06 | Real EOS on every EOS fixture; cap-only stop is not EOS | `Q4-8K-COLD` (quality block) | P6.1 |
| H-DD-07 | 20/20 tools parse; malformed returns declared error, zero crash/hang | `Q4-8K-COLD` (quality block) | P6.1 |
| H-DD-08 | 60 min, 200 requests, zero failed, RSS `<= 2%`, no fd/thread growth | `Q4-SUSTAIN-60M` | P6.1 sustained |
| H-DD-09 | p95 cancel-to-stop `<= 1 s`; no cross-session leak | `Q4-CANCEL-ISO` | P6.1 |
| H-DD-10 | Beyond-memory 4k cell under a plan; read-ahead pair; fail before allocation | `BEYOND-4K-RA-ON`, `BEYOND-4K-RA-OFF`, `BEYOND-OVERCOMMIT-REJECT` | P6.2b expansion; **not** P6.1 |
| H-DD-11 | 4k parity; real EOS; 30 min sustaining; zero leak | `MUSE-*` | P6.2a second graph; **not** P6.1 |
| H-DD-12 | Fresh install; start/status/stop/restart; no weights shipped | (release package) | P6.1 packaging; **not a benchmark cell** |

H-DD-01..03, -05..09 and -12 are the P6.1 daily-driver hypotheses. H-DD-04 is an
early feasibility hypothesis only. H-DD-10 and H-DD-11 feed P6.2b and P6.2a and
never the P6.1 gate. The Ada product-qualification cell is the measured cell of
O-REV-9; the Pascal research-control cell is separate and is never cross-credited
(D-REV-3).

## 4. Not declared as a cell (and why)

These rows are deliberately **not** declared cells. Naming them here keeps no
reader from treating a manifest row as a covered cell.

| Asset | State | Why not declared |
| --- | --- | --- |
| M-09 Ling-3.0-tiny (small hybrid) | Digested | No P0.1b workload contract and no declared quality gate; a cell cannot name a gate, so it stays undeclared until its own contract exists (brief Stop) |
| M-16 DeepSeek-V4.1-Flash | Digested | No P0.1b contract; a separate contract is required when it is exercised; a Flash-Next result does not transfer |
| M-15 Flash-Next set B | Digested | Alternative beyond-memory set; separate contract; not a substitute for set A |
| M-02..M-05 | Digested | Alternative Muse variants; the named second-graph variant is M-06 only |
| M-07, M-08 Inkling-2-Mini | Digested | Recorded alternative second graph; needs its own owner record and contract; the native pack index is unverified |
| M-10..M-12 compact Qwen3 | Header-coverage | Not digested; identity incomplete; a result on one does not transfer to another |
| Sidecars / drafters / projectors | Unpaired | No pairing manifest; adding or removing a sidecar must not change target output |
| M-01 derived dense-trunk pack | Rejected carrier | Not a base |

## 5. What this matrix does not establish

- No cell has a result; every `result` is a `NOT_RUN` disposition.
- No quality gate is `PASS`; references that are unavailable keep the gate
  `NOT_RUN`, and WC-03's prior engine-side `FAIL` stays on record (P0.1b).
- No baseline or target was written after data; unresolved numeric values are
  `BLOCKED: architect input`, not invented.
- No task box is ticked; the independent audit owns every tick.
