# Model-workload rows on the two GPU hosts — 2026-12-31

The first executions of the model-workload run class defined in
[`docs/GPU-TEST-PROCEDURE.md`](../../../../docs/GPU-TEST-PROCEDURE.md): the
fixture battery on both hosts, and the three rows that need a real open GGUF
artifact on the device — live-lane LQ-016, live-lane LQ-018 and the served
device request — on the host that holds the artifact.

Two public host labels only: **host-ada** (the approved machine that owns
exactly one GPU, the primary host for this class) and **host-pascal** (the
two-cell machine). No hostname, address, serial, UUID, path or topology appears
here.

Labels used below: **[measured]** is a value this session's runs printed;
**[inspected]** is a value read from the tree or the host without a run.

## Revisions exercised

| Object | Value |
| --- | --- |
| Code the runs executed | `cc724c10e4e0adc12ff37d7d83e13321b5588c08` (batteries on both hosts), `9c4f4457ca85a0550873638b896ff95414479056` (workload rows' tree) |
| Runner file exercised | `e42255b5247782b2f0b6302b195e024da505f0a6` (`scripts/run-gpu-workload.sh`; the ada checkout at the tree above carried this file beside the built tree) |
| Run revision shape | a scratch integration of `origin/main` `cd8ac694` with the fixture procedure and the request-id join lane `173c307b` merged in, so one revision carried both the tracked battery and the join the device rows exercise |
| nvdriver identity at the ada run | `PASS nvdriver master 056e4c3972e6bc1f957bb728f8ecd86b97433d0f` [measured, verified before and after] |
| Rust identity | `PASS rust stable 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25` [measured] |

The runs are history at those revisions. They feed no P5 row, no qualification
row and no cross-cell credit.

## Findings

| Id | State | Row | Measured | Owner | Resolution criteria |
| --- | --- | --- | --- | --- | --- |
| F-MW-01 | **CLOSED** (see below) | `live-lane.LQ-018` — the device does not reproduce the pinned calibration reference | cell `ada-cell-0` (sm_89), artifact model `qwen3.8-2b` quant `Q6_K`, code `9c4f4457ca85a0550873638b896ff95414479056`, runner `e42255b5247782b2f0b6302b195e024da505f0a6`: the CPU oracle digest differs from the pin at position 0 (`4e75385a…` vs pinned `8dccc98b…`) and position 1 (`62466d22…` vs pinned `5d490939…`); device-vs-oracle `max_abs 7.738166e-1` and `8.763494e-1` against declared `atol 1e-3 rtol 1e-3`, argmax equal at both positions (57590, 248046) | PT-0015 calibration parity (the same partition that owns the LQ-018 row); device work by the lane holding the ada cell | **met, by the owner ruling and a re-run:** the row is re-declared into the engine-parity class row and the unchanged exact-F32 row, and both reported `ok` on a real cell (`pascal-cell-2`) against the same pinned artifact and the same pinned digests — tokens `[57590]`, stop `eos`, argmax equal at both positions, class fractions 3.384419e-2 and 3.287374e-2 inside the measured 3.4e-2 bound, strict row 9.336472e-4 and 1.339912e-3 under WC-03. The criteria this finding was opened with required LQ-018 `ok` on the ada cell with the ada oracle's digests matching the pin; that condition is not F-MW-01's and is now stated as F-PT-0016-02's resolution criteria, defined in `openspec/changes/product-accelerator/evidence/pt0049-engine-parity-class.md` |

F-MW-01 is the model-workload acceptance leg that was **not green** in the run
above: work waiting on "the device reproduces the reference for Qwen3.8 2B" was
blocked while this row was red. The README already records the same disagreement under
model-level correctness — "the Qwen3.8 graph runtime failed all 36 compared
positions against the independent CPU oracle … worst per case 0.59 to 0.77",
from record `openspec/changes/product-core/evidence/p12b/00-summary.md` — and
this device row is the same defect measured on the cell, not a new one and not a
smaller one. Nothing was retried into green, no tolerance moved, and `src/` was
not changed for it.

**Closed by PT-0049.** The owner ruled on this row that the engine must be
validated the way every engine that quantizes activations and the key/value
cache is validated, so the row is now two: the engine-parity class row it never
had, and the exact-F32 row under the predeclared strict pair, unchanged. Both
passed on `pascal-cell-2` against this artifact and these digests — tokens
`[57590]`, stop `eos`, argmax equal at both positions, class fractions 3.384419e-2
and 3.287374e-2 inside the 3.4e-2 measured bound, strict row 9.336472e-4 and
1.339912e-3 under WC-03. The record is
`openspec/changes/product-accelerator/evidence/pt0049-engine-parity-class.md`.
The digest disagreement on the ada cell is not a model failure of this row and is
carried by F-PT-0016-02, which stays open until the same oracle runs there.

Rows that did pass in the same run, so this verdict is not the whole record:
`workload.headroom`, `workload.artifact-identity`, `workload.tokenizer`,
**`live-lane.LQ-016`** (device prefill repeatability, 25.93 s),
**`workload.served.device-request`** (two real requests answered on the device
with a real admitted request id and the `placement-set` line),
`workload.rows.pair` and `workload.rows.head-resident`.

## host-pascal — the two-cell machine

### Fixture battery

Executed as `python3 -B scripts/rebuild.py -- bash scripts/run-gpu-tests.sh` with
`CUDA_VISIBLE_DEVICES=0`, cell label `pascal-cell-0`, one wrapped rebuild:

```text
GPU tests executed:
  readiness.device-node        PASS
  readiness.watchdog           PASS
  readiness.model-server-ports PASS
  readiness.page-cache         NOT_RUN  needs root and changes host state
  readiness.clean-tree         PASS
  build.cuda-binary            PASS
  fixtures.cuda.bigram         PASS
  fixtures.cuda.residual       PASS
  fixtures.cuda.contextual     PASS
  device.identity              PASS   CUDA gpu-0 cell=pascal-cell-0 sm_61, driver=proprietary (proc_version), nvrtc=12.9
  check-cuda                   PASS   CUDA parity PASS (atol=0.00001, rtol=0.00001)
  live-lane.LQ-009             PASS
  live-lane.LQ-010             PASS
  rows.residency-format        PASS
  rows.request-id-join         PASS   a served request row carries the admitted id
  live-lane.LQ-016             NOT_RUN  needs the pinned artifact; the model-workload class runs it
  live-lane.LQ-018             NOT_RUN  needs the pinned artifact; the model-workload class runs it
  served.device-request        NOT_RUN  needs the pinned artifact; the model-workload class runs it
  model-workload.gpu           NOT_RUN  the model-workload class runs it
```

The request row measured in that run, id redacted to its shape [measured]:

```text
residency-request: scope=request req=chatcmpl-rustilio-<pid>-<clock>-<seq> hits=2 misses=2 hit_bytes=0 miss_bytes=0 bytes_read=8192 … window_bytes=0 read_ahead_bytes=0
```

### Model-workload rows

`NOT_RUN` with the artifact as the named blocker:

```text
GPU tests executed:
  workload.artifact-identity     NOT_RUN  this host holds no open GGUF of the engine's model; nothing is downloaded for a test
  live-lane.LQ-016               NOT_RUN  no artifact of the engine's model on this host
  live-lane.LQ-018               NOT_RUN  no artifact of the engine's model on this host
  workload.served.device-request NOT_RUN  no artifact of the engine's model on this host
```

[measured] The host's model store holds Qwen3.8 27B artifacts (Q4_K_M class,
18.50 GB sets) and one 27B Q4_K_S-MIX set. Neither cell can host a 27B set
(11 GiB and 8 GiB of device memory, and the cells carry a live image-generation
service and a live speech service), and the packed device path is the Qwen3.8 2B
family, so no artifact present on the host executes these rows. Copying the
1.6 GB artifact from host-ada would change a host that is at 100 % on the data
volume; the mandate was artifacts already present, so the row stays `NOT_RUN`.

## host-ada — the approved one-GPU machine

### Fixture battery

Same script, cell label `ada-cell-0`, `CUDA_VISIBLE_DEVICES=0`, wrapped as one
rebuild with `--ci` (the host's preinstalled toolchain; nothing installed):

```text
GPU tests executed:
  readiness.device-node        PASS
  readiness.watchdog           NOT_RUN  no watchdog device node on this host
  readiness.model-server-ports NOT_RUN  a model server is bound on the host
  readiness.page-cache         NOT_RUN  needs root and changes host state
  readiness.clean-tree         PASS
  build.cuda-binary            PASS
  fixtures.cuda.bigram         PASS
  fixtures.cuda.residual       PASS
  fixtures.cuda.contextual     PASS
  device.identity              PASS   CUDA gpu-0 cell=ada-cell-0 sm_89, driver=nvdriver (proc_version), nvrtc=12.4
  check-cuda                   PASS   CUDA parity PASS (atol=0.00001, rtol=0.00001)
  live-lane.LQ-009             PASS
  live-lane.LQ-010             PASS
  rows.residency-format        PASS
  rows.request-id-join         PASS
  live-lane.LQ-016             NOT_RUN  the model-workload class runs it
  live-lane.LQ-018             NOT_RUN  the model-workload class runs it
  served.device-request        NOT_RUN  the model-workload class runs it
  model-workload.gpu           NOT_RUN  the model-workload class runs it
```

Two facts belong in the record and neither is a claim: the engine's own identity
line reports `driver=nvdriver` on this cell — the alternate driver is already
provisioned there and this run installed, loaded, unloaded and reset nothing —
and a model server holds a port on the host throughout. Both are properties of
the host, recorded, not changed. No comparative driver claim follows.

### Model-workload rows

Artifact, recorded as model name and quant only: **qwen3.8-2b, Q6_K**
(1,606,323,584 bytes), the identity `tests/calibration_parity.rs` pins; the run
compared the size and the whole-file digest before any row and they matched
[measured]. The tokenizer was the family `tokenizer.json` the host already held
[measured, 12,809,320 bytes].

```text
GPU tests executed:
  workload.headroom              PASS     15902 MiB free on gpu-0, at or above the 6144 MiB floor; no service stopped or reconfigured
  workload.artifact-identity     PASS     model=qwen3.8-2b quant=Q6_K matches the pinned identity
  workload.tokenizer             PASS
  live-lane.LQ-016               PASS     device_prefill_is_repeatable_within_each_path reports ok on gpu-0
  live-lane.LQ-018               FAIL     the device does not reproduce the reference
  workload.served.device-request PASS     two real requests answered 200 on gpu-0 with RUSTILIO_PROFILE=1
  workload.rows.pair             PASS     each request printed exactly two residency rows
  workload.rows.head-resident    PASS     each served row carries head_resident=- (a build without the counter set)
```

[measured] LQ-016 finished in 25.93 s with one test passing and six filtered
out. [measured] Headroom before the class started was 15,902 MiB free with no
compute application on the device: the live serving stack was resident in no
device memory at that moment, so the class ran beside it and stopped nothing.
Free memory was read again by the runner itself at the start of its own row.

### LQ-018 fails, and the failure is not softened

The row is a real FAIL on this cell [measured]. Position 0 and position 1 both
report the oracle digest from this host's CPU reference as different from the
digest the pin declares, and the device output differs from the oracle by
`max_abs 7.738166e-1` and `8.763494e-1` against a declared tolerance of
`atol 1e-3 rtol 1e-3`; the argmax is equal at both positions (57590 and 248046).
It is the same disagreement the README records under model-level correctness.
The row is not retried into green, no tolerance was moved, and nothing under
`src/` was changed for it. It is carried as **F-MW-01** in the findings table
above, OPEN, with its resolution criteria.

### The served device request

The engine served the artifact on a private loopback port with
`RUSTILIO_PROFILE=1`, was sent two requests, and was stopped by the runner.
Its own placement rows, before any request [measured]:

```text
placement-plan: gpu_bytes=1543234560 gpu_scratch_bytes=8941600 ram_cache_budget_bytes=53687091200 ssd_backing_bytes=0 artifact_bytes=1595361536 window_bytes=4194304 …
placement-set: device_tensors=187 device_bytes=1543234560 streamed_tensors=0 streamed_bytes=0
Qwen3.8 context: 1024; output ceiling: 1024
Qwen3.8 CUDA chat ready: http://127.0.0.1:<port>/v1/chat/completions
```

The rows the first request printed, id redacted to its shape [measured]:

```text
residency-request: scope=request req=chatcmpl-rustilio-<pid>-<clock>-<seq> hits=17 misses=7 hit_bytes=28560 miss_bytes=11760 bytes_read=29360128 fills=7 evictions=0 … window_bytes=4194304 read_ahead_bytes=29348368
residency: scope=cumulative hits=4688 misses=454 hit_bytes=1343740944 miss_bytes=201728624 bytes_read=1904214016 fills=454 evictions=0 used_bytes=230686720 budget_bytes=53687091200 window_bytes=4194304 … read_ahead_bytes=1702485392
PROFILE v=1 req=chatcmpl-rustilio-<pid>-<clock>-<seq> cell=ada-cell-0 lane=model-workload backend=cuda path=batched prompt_tokens=17 … file_bytes=29360128 cache_hits=17 cache_misses=7 head_resident=- … session_alloc_bytes=20201472 prepare_ms=0.648 queue_ms=0.009 prompt_ms=1645.402 total_ms=2421 shape=json stop=eos generated_tokens=7 n=1
```

The second request printed its own pair under its own id, with the cumulative
totals raised by exactly its delta [measured]. So on the device: the placement
plan put 187 tensors and 1,543,234,560 bytes on the card with nothing streamed,
the request row joined the admitted id and never the placeholder, the tiered
cache served 17 hits and counted 7 misses that the second request did not pay,
and each request printed exactly two residency rows.

A refusal worth recording: the first attempt at the served row named a
same-family `tokenizer.json` that does not match the engine's pinned tokenizer
digest, and the engine refused the run by name (`tokenizer.json does not match
the pinned official artifact`) instead of loading it. The pinned file was
already on the host, so the row ran; nothing was downloaded and no source was
changed.

### Environment findings (both named, neither a device result)

1. **rustc hard-faulted on this host while building the model-workload test
   binaries.** The same `rustc 1.101.0 (4fe83d837 2026-12-22)` that builds the
   fixture battery and every earlier revision on this host died with SIGSEGV in
   the compiler driver on `tokenizers`, `candle-core` and `gemm-c64` in turn —
   different crates per attempt, so not a deterministic source fault. Single-job
   builds with `CARGO_INCREMENTAL=0` and a raised process stack size completed,
   and the same revision plus feature set built without incident on host-pascal
   [measured]. A row that hit the fault keeps `FAIL` with "the test binary did
   not build at this revision on this host, so the row executed nothing" — it is
   never reported as a device mismatch or a device pass.
2. **The rebuild wrapper was not used for the workload rows on this host.** The
   wrapper assigns a fresh target directory per run, which forces the cold build
   the fault above lands on. The rows ran from the warm target directory with the
   identities recorded separately: `rustc 1.101.0 (4fe83d837 2026-12-22)` and
   `PASS nvdriver master 056e4c39…` verified before and after the rows [measured].
3. **A red release gate seen during this work was a local tag-state artifact, not
   a repository defect — reconciled and withdrawn.** `scripts/check-release.py`
   failed in the shared development checkout with "alpha tag
   v0.1.0-alpha.62 is not on the main line's ancestry after the base". The cause
   is that checkout's own tag refs: 81 alpha tags exist locally and 81 upstream,
   but 12 point at different commits, and the local targets are on no published
   branch (the local `v0.1.0-alpha.62` points at an object that predates the
   history rewrite). A clone of that checkout inherits the same tag refs even
   after re-fetching, because a clone's origin is the checkout. In a full clone
   of the canonical remote at `d647dd8` the same gate prints
   `PASS count=3 limit=5 remaining=2 latest=v0.1.0-alpha.81` [measured], and on
   this branch's tip it counts the branch's own commits instead. No repository
   fix was needed and none was made; the false red is not carried into this
   record.

## Gates at this tip

Run from a full clone of the canonical remote at `b72460b12c36db264eeaaed77cc3eaf6ed14df06`
(so the tag set is the published one), one wrapped rebuild each, a dedicated
nvdriver clone and a fresh target and temp directory [measured]:

- `scripts/check-release.py` at `b72460b`: `PASS count=4 limit=5 remaining=1
  latest=v0.1.0-alpha.81`. The commit that adds this record is the fifth change
  in the window, so the gate at the branch tip requires the release to be cut
  now, without rewriting history: the landing commit is the `v0.1.0-alpha.82`
  record and tag, and this branch does not cut it.
- `bash scripts/check-local.sh` (wrapped): **rc=1**, and the only red rows are
  the suite's seven documented baseline rows (`semantic-scan`, `secret-scan`,
  `charset`, `manifest-join`, `proof-gate`, `spec-index`, `completion-audit`);
  the release gate, formatting, 224 test results, Clippy, release build and the
  three integer fixtures all pass.
- `bash scripts/run-aiggp-gates.sh` (wrapped, `DEVGATE_ROOT` inside the
  checkout): **rc=1**, `totals: 23 OK, 7 FAIL, 2 NOT_RUN` — the same documented
  baseline for the same seven red gates and two `NOT_RUN` rows. Measured, not
  green.

## What this record does and does not establish

Establishes: the fixture battery passes on both cells at the recorded revisions;
the model-workload class executes on the ada cell against a real open Q6_K
artifact; the artifact identity, headroom, per-request pair and head-resident
rows are recorded with the request id redacted.

Does not establish: any speed, fit, quality or support claim; any P5 row; any
cross-cell or cross-lane credit (D-REV-3); any claim about the alternate driver.
The CPU side stays the oracle, never a product backend or fallback.
