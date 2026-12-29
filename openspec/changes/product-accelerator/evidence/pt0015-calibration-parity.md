# PT-0015 — P5.1b calibration parity and fit (SL-0016)

**Partition:** PT-0015, change `product-accelerator`, slice SL-0016
**Date:** 2026-12-29 (all times UTC)
**Tasks:** 2.1 to 2.6 (`openspec/changes/product-accelerator/tasks.md`)
**Requirements:** product-accelerator-10, -02, -03, -04, -13
**Harness:** `tests/calibration_parity.rs`
**Head this note was opened at:** `f6df543b621b7a31013d6420ba0428858dcf9b0c` (the
branch was cut from `v0.1.0-alpha.53`; later edits of this note land on later
heads)

> **Read this first.** This record lands the minimal packed calibration path and
> the predeclared parity contract for the Qwen3.8 2B Q6_K calibration artifact.
> The path is **CPU-first**: the reference half runs on the CPU alone, the device
> half is a `cuda`-gated ignored test the accelerator lead runs inside an
> approved stock-device window. **The device parity row (2.5) and the fit row
> (2.6) are `NOT_RUN`** in this partition: there is no current same-cell P5.1a
> PASS, so no device step is authorised. No model was loaded, no device was
> opened and no measurement was taken by this writer. The primary model stays
> **BEHAVIOR-PENDING**.

## Outcome in one table

| Task | State | One-line reason |
| --- | --- | --- |
| 2.1 primary candidate declaration | recorded; model `NOT_RUN` | Qwen4 35B-A3B named as a header-only candidate; product-accelerator-03 bars header metadata as proof of anything |
| 2.2 calibration artifact declaration | recorded | the exact Qwen3.8 2B Q6_K artifact, length and whole-file SHA-256 pinned; the second graph is not declared here |
| 2.3 prerequisites | mixed | P1.1, P3.2a and P4.1 satisfied; the same-cell P5.1a PASS is **not** satisfied (stock arm `NOT_RUN`) |
| 2.4 CPU-reference capture | reference on record; re-capture `NOT_RUN` | the P1.2 CPU reference for the pinned case is already in `q35_pins.bin`; the exact re-capture command is recorded and the lead reruns it |
| 2.5 device reproduction | `NOT_RUN` | no stock-device window; tolerance and the exact command are predeclared here |
| 2.6 fit and usable context | `NOT_RUN` | needs a measured device allocation; primary model BEHAVIOR-PENDING |

## 2.1 Primary metadata candidate — candidate only

`inspected`, from `openspec/changes/product-accelerator/design.md` (point 4).

| Field | Value |
| --- | --- |
| Model | Qwen4 35B-A3B |
| Declared size | 38.58 GB |
| Hardlinks | three |
| Experts | 8 of 256 active |
| Block kind | SSM and attention mixed, embedded `nextn` |
| Status | **candidate only** |

This is a declaration read from the design, not a load, a fit check or a run.
File-header metadata is not proof of completeness, fit, pairing or usable
context (product-accelerator-03): the candidate's model row is `NOT_RUN` with
blocker "no whole-file device run exists" and is called BEHAVIOR-PENDING in any
narrative. No byte of it was read in this partition.

## 2.2 Calibration artifact — the exact artifact, not a generic small model

`inspected`, from three independent records that agree:

| Field | Value |
| --- | --- |
| Model | Qwen3.8 2B Q6_K (portfolio manifest `M-13`) |
| Length | 1,606,323,584 bytes |
| Whole-file SHA-256 | `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df` |
| EOS token | 248046 (`tokenizer.ggml.eos_token_id`) |
| Vocabulary | from the embedding row count; the oracle and the packed path agree on it at run time |

The identity is the same triple in three places: the pin file
`tests/fixtures/graph_oracle/q35_pins.bin` (parsed by `src/oracle/contract.rs`),
the first-model serving path `src/local_chat_api/qwen35.rs` (`PACK_SIZE`,
`PACK_SHA`), and the PT-0009 record `product-efficiency/evidence/p41a.md`. The
harness declines a run whose pin does not match this pair
(`declared_tolerance` in `tests/calibration_parity.rs`), so a different small
Qwen3 cannot be substituted silently.

The second graph is **not** declared here. Its device-path qualification is
P5.2 (task 3.5) and the product-release rerun P6.2a, with no cross-credit
(O-REV-1).

## 2.3 Prerequisites

| Prerequisite | State | Citation |
| --- | --- | --- |
| Current same-cell P5.1a PASS | **not satisfied** | the GA107M early-testing cell records the stock fixture gate `NOT_RUN` (`docs/qa/2026-12-28-product-accelerator-qual-ga107m-early-cell.md`, task 1.4); the 2026-12-29 driver-support window records the alternate-driver gates but claims no stock fixture PASS and no cell qualification (`docs/qa/2026-12-29-product-accelerator-ga107m-driver-support-window.md`, "What this note does not claim") |
| P1.1 verified artifact identity | satisfied | the identity tuple and held-descriptor rule (`product-core` tasks 1.1a.1, 1.1b.1); the harness checks length then whole-file SHA-256 before any tensor byte (`src/oracle/qwen35.rs::Oracle::open`) |
| P3.2a admission | satisfied | `product-core` task 1.2a.3 (the P3.2a resource contract applied at admission, checked); resource contract `product-measurement/resource-contract.md` |
| P4.1 packed operators | satisfied | the packed Q6_K kernel landed in the serving path with the real model (`product-efficiency/evidence/pt0012-device-q6k.md`), built on the checked layout of `product-efficiency/evidence/p41a.md` and the synthetic Q6_K evidence of `product-efficiency/evidence/p41b.md` |
| Calibration backend brought up in P5.1b, not depending on P5.2 | satisfied | this harness is that backend: `tests/calibration_parity.rs` drives `FileBackedQwen35` over the P4.1 operators with an explicit CUDA backend and no P5.2 contract |

**The same-cell P5.1a PASS is the one prerequisite that does not hold.** It is a
hard stop: no device step follows a non-passing P5.1a (tasks.md 1.4, "always
stops — no model step follows"). 2.5 and 2.6 therefore stay `NOT_RUN`.

## 2.4 The P1.2 CPU reference on the pinned input

**Pinned input.** Corpus case `S-1`: 28 prompt ids, expected stream `[57590]`,
stop token 248046 (`eos`). Pinned in `q35_pins.bin`; the harness does not
re-derive it (`CALIBRATION_CASE` in `tests/calibration_parity.rs`).

**The reference is on record.** `inspected`: the pin file already holds the two
P1.2 CPU-reference logit digests for `S-1` (positions 0 and 1), written from the
recorded reference run by `scripts/gen-graph-oracle-pins.py`. That is the
recorded reference for the calibration graph on the pinned input; it is not a
new read in this partition.

**Re-capture command (lead).** The reference half runs on the CPU alone:

```text
RUSTILIO_CALIBRATION_MODEL=<artifact-dir> \
  cargo test --locked --features gguf,qwen36-tokenizer \
  --test calibration_parity the_pinned_reference_reproduces_from_the_artifact \
  -- --ignored --nocapture
```

`<artifact-dir>` is the directory that holds the one `.gguf` (or the file
itself). The test prints the stream, the stop and a per-position digest block
between `ORACLE_DIGEST_BEGIN` and `ORACLE_DIGEST_END` in the format the pin
generator reads back, and fails if the reference stream or stop differs from the
pin. Re-capture `NOT_RUN` until the lead runs it; the recorded reference above
is what the run must reproduce.

## 2.5 Device reproduction and the predeclared tolerance

**Tolerance, declared before any run.** The CPU-versus-device comparison is
judged under the **WC-03 pair, `atol = 1e-3`, `rtol = 1e-3`**
(`product-accelerator-02`). This is the workload-contract pair already declared
for this artifact in
`openspec/changes/product-core/evidence/p12b/00-declarations.md` and carried in
the pin file as `WC03_TOLERANCE`; it is adopted here, not invented. The harness
refuses a pin whose tolerance is not this pair.

**Pass condition.** Exact same-artifact greedy token streams, the same stops and
EOS (`stop` token left out of the stream), every teacher-forced logits vector
finite, and every value within `atol + rtol * abs(reference)` at every compared
position. Any deviation is a test failure — a `FAIL` row, never a soft report.

**Exact device command (lead), inside an approved stock-device window:**

```text
RUSTILIO_CALIBRATION_MODEL=<artifact-dir> \
  cargo test --locked --features gguf,qwen36-tokenizer,cuda \
  --test calibration_parity the_device_reproduces_the_reference_within_the_declared_tolerance \
  -- --ignored --nocapture
```

The test opens the one held file for both paths, checks the oracle identity
against the pin before any tensor byte, prepares `FileBackedQwen35` on
`Cuda::new(0)` with Q4_0 KV and no CPU fallback, generates greedily, then
teacher-forces the expected ids into both paths and compares each position after
anchoring the oracle to the pin. It prints `DEVICE` and per-position `POSITION`
lines.

| Field | Value |
| --- | --- |
| Result | `NOT_RUN` |
| Blocker | no current same-cell P5.1a PASS (2.3), so no device step is authorised; the stock-device window is scheduled by the lead |
| Owner | accelerator lead |
| Expiry | the next approved stock-device window; not carried to a later one |

## 2.6 Fit and usable context — BEHAVIOR-PENDING

`NOT_RUN`. Fit and usable context are read from a measured device allocation
(the placement-plan line and residency counters a run prints), and no device run
exists. The method the run will follow: read the pre-backend placement plan
(`gpu_bytes`, `ram_cache_budget_bytes`, `ssd_backing_bytes`, `artifact_bytes`,
`window_bytes`) and the process-cumulative residency counters after generation,
then state fit and usable context against the cell budget. Until then the
primary model Qwen4 35B-A3B is **BEHAVIOR-PENDING** — a non-gate label, never a
gate value and never an evidence class (product-accelerator-13).

| Field | Value |
| --- | --- |
| Fit | `NOT_RUN` |
| Usable context | `NOT_RUN` |
| Blocker | the same missing device run as 2.5 |
| Owner | accelerator lead |
| Expiry | the next approved stock-device window |

## What the harness proves and what it does not

- It **contains** the packed-path wiring (P4.1 operators through
  `FileBackedQwen35`) and the tolerance contract that, when the device half
  runs, compares it against the P1.2 CPU oracle on the same pinned artifact.
  The executed CPU-half test asserts the reference stream and stop only; the
  packed path and any CPU-versus-device comparison are `NOT_RUN` here.
- It **does not** prove device parity, fit or usable context: those need the
  device run and are `NOT_RUN`. No `PASS` is claimed for product-accelerator-10,
  -02, -03, -04 or -13.
