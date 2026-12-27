# P3.1a - matched-benchmark measurement contract (declare baseline and cells)

**Status:** P3.1a working record; documentation only. This file **declares** the
benchmark contract before any measurement cell exists. It records **no result**:
every cell it declares is `NOT_RUN` as a disposition, and `NOT_RUN` is never used
here as an evidence class. No model was read, loaded or run; no device, driver,
download, network or CI action was taken.
**Package:** `product-measurement` under `local-inference-2026`.
**Slice:** SL-0009 (P3.1a). **Owned requirements:** product-measurement-01,
-06, -07, -09, -10.
**Consumed artifacts (accepted):** the P0.1a baseline pin and the P0.1b workload
contracts, portfolio manifest and D-LI ratifications. P3.1a needs no path or
model run (brief `sprints/01-matched-benchmark.md` line 3).
**Brief is the spec:** [`../sprints/01-matched-benchmark.md`](../sprints/01-matched-benchmark.md);
requirements in [`../specs/matched-benchmark/spec.md`](../specs/matched-benchmark/spec.md);
design in [`../design.md`](../design.md).

The contract files in this directory are:

- [`cell-key-schema.md`](cell-key-schema.md) - the cell key and its observability map.
- [`manifest-template.md`](manifest-template.md) - the pre-run manifest template.
- [`cell-matrix.md`](cell-matrix.md) - declared cells and the H-DD routing.

---

## 1. P0 baseline pin (inherited, `inspected`)

The baseline is the P0.1a evidence-tree pin recorded in
[`../../product-evidence/ledger.md`](../../product-evidence/ledger.md) and accepted
as SL-0001:

| Item | Public identity | Role |
| --- | --- | --- |
| Evidence tree | `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; tree `fadc8872b0e10858efb96555345068954fee97d8`; 2026-12-25 02:15:35Z | The immutable P0.1 baseline |
| Docs-only successor | `258b785db9ba3a2cedd95996c3157655021e5675`; tree `2ffc8446403a1d22cc9d2a7122e740ae07e8c273` | Snapshot/review evidence only; **not** baseline |

The P0.1b portfolio manifest was accepted as SL-0002 at
`87b52e4873914743192588f0c2b6be2e1fe49a1e` (`1c138bc84bfbcafa3a6ccc56f1bfb440c55cd2ee`
is SL-0001's integration); its own provenance statement says it
restates no pin. The inherited facts are `inspected`; a document is not a
measurement. This contract re-derives no pin, moves no pin and treats no review
document, working tree or snapshot as baseline.

**Consumed identity state.** The manifest holds 16 asset rows; **13 are digested**
(M-01..M-09, M-13..M-16) under the D-LI-03 first-measurement amendment with a
measured `(dev, ino, len, mtime, ctime)` tuple and a whole-file SHA-256, and **3**
(M-10..M-12) remain header-coverage candidates. Digesting a file is not a
completeness, fit, pairing, usable-context or run claim. A declared cell may name
only a digested row; no cell in [`cell-matrix.md`](cell-matrix.md) rests on
M-10..M-12.

## 2. Evidence vocabulary (one class per claim; `NOT_RUN` is a disposition)

Every claim in a cell record carries exactly **one** evidence class:
`measured`, `inspected`, `inferred` or `unverified` (ev-env-05). `NOT_RUN` is a
gate/disposition value and is **never** an evidence class. A claim does not
change class without a new recorded result.

| Artifact in this slice | Evidence class | Why |
| --- | --- | --- |
| This contract and its templates | `inspected` | A document; no run exists |
| Inherited P0.1a pin | `inspected` | Accepted ledger record |
| Inherited P0.1b digests / identity tuples | `measured` | Whole-file SHA-256 reads under D-LI-03 (P0.1b) |
| Declared cell quality gate, target, sample floor, stop rule | `inspected` | Predeclared in this contract, before data |
| Declared cell result (this slice) | `NOT_RUN` (disposition) | No path and no run; never a class |

A hypothesis is never a result. A target or threshold declared here is not a
measurement, a sign-off or a support claim.

## 3. Cell key (written before the run)

The full cell key is defined field-by-field in
[`cell-key-schema.md`](cell-key-schema.md). It names, at minimum:

model identity and physical files, tensor-level quant, graph family, context,
slot or batch, feature state, backend/device class, page state, build and input
hashes, baseline reference, target, minimum sample count, stop rule and quality
gate (product-measurement-01).

A result whose cell key or run manifest was not written before the first sample,
or whose observed cell differs from the declared key, is **non-comparable** and is
excluded from every target and release gate.

## 4. Metric definitions (distinct, predeclared)

Prefill rate, TTFT and decode rate are three distinct quantities and are never
interchanged. Decode uses **actual** generated tokens, never the requested
maximum.

Let, per sample: `P` = prompt tokens; `N` = actual generated tokens (counted from
the token stream, excluding the prompt, never the requested cap); `t_send` =
client request send; `t_first` = first generated token available to the client;
`t_last` = last generated token available.

| Metric | Definition | If the observation is absent |
| --- | --- | --- |
| Prefill rate | `P / (t_prompt_done - t_prompt_start)` where the engine exposes a distinct prompt-processing interval | `NOT_APPLICABLE` for that path; **never** substituted by TTFT and never inferred |
| TTFT | `t_first - t_send` (queue + prefill + first-token sampling) | No TTFT figure; sample excluded |
| Decode rate | `(N - 1) / (t_last - t_first)` for `N >= 2` | `N < 2` gives no decode figure; never `0`, never `N / elapsed` |
| Tokens observed | `N`, the actual generated count | Missing `N` excludes the sample from decode posting |

- A reasoning trace that emits no answer is not a fast answer; the decode figure
  describes generated tokens only.
- Prefill and TTFT are reported with `n`; the decode percentile carries the same
  `n` and the per-sample stop reason.

**Percentiles are recomputable from raw samples.** Let `x_(1) <= ... <= x_(n)` be
the ordered samples:

- **median (p50):** `x_((n+1)/2)` for odd `n`; `(x_(n/2) + x_(n/2 + 1)) / 2` for
  even `n`.
- **p10:** nearest-rank, `x_(ceil(0.10 * n))`.
- **p95:** nearest-rank, `x_(ceil(0.95 * n))`.

No median from a different `n` is quoted beside another cell's band. A percentile
without its `n` is underpowered and is not performance evidence.

## 5. Minimum samples and percentiles (declared before the run)

- The minimum sample count is **declared in the ledger before the run**
  (product-measurement-09). For **every** cell class the numeric floor is
  `BLOCKED: architect input (see evidence-governance-addenda)`, except where a
  ratified H-DD value already names one: **H-DD-04** names `>= 20` samples for its
  p10 feasibility check only. No sample floor is invented here; a value added
  after a result is invalid.
- **A single sample is a smoke result** and is labelled `smoke`; it is never
  performance evidence and yields no percentile band or target.
- A band from fewer than the declared minimum is labelled `underpowered`; no
  target is claimed from it.
- The reported percentiles are exactly median (p50), p10 and p95, with the method
  in Sec. 4. Any additional percentile is a new dated contract.

## 6. Cold and warm: resolved from a recorded page-cache inspection

Cold and warm are **distinct cells**, not one cell with a flag. They are defined
only by a pre-sample inspection of the model's backing files, recorded in the
manifest before the run (product-measurement-06, -07).

Required per cold/warm cell, recorded in the manifest **before** the first sample:

1. **Backing files** - the exact physical files of the digested manifest row
   (a shard set lists every shard; a multi-name inode is one backing file).
2. **Drop method** - the operation applied to those files for a cold run, named
   with its mechanism and the exact parameters used. The inspection and the drop
   are recorded, not merely asserted.
3. **Pre-sample inspection output** - the measured resident page count or bytes
   for each backing file, taken immediately before the first sample, with the
   inspection tool/revision and the command form. Repo-relative paths only; a
   location that exists only on a machine is described, not pasted (ev-env-02).
4. **Resident-page threshold** - declared in the manifest before the run. Default
   contract values: **cold** accepts only `resident_bytes <= 1%` of the total
   backing-file bytes; **warm** accepts only `resident_bytes >= 90%`. A cell may
   declare a different numeric threshold, but it is fixed before the run.

**Resolution rule.**

- **cold** is accepted only when the pre-sample inspection reports the backing
  files evicted **at or below** the declared threshold.
- **warm** is accepted only when the same prompt is repeated on the same cell
  with **no intervening drop**, and the inspection taken before the repeat
  reports them resident **above** that threshold.
- If the drop method, the inspection output or the threshold is absent, or the
  output does not match the claimed state, the page state is labelled `unknown`
  and the cell is excluded from cold/warm claims. Warm reuse is not a free
  speedup, and a cold result is not a sustained result.

Because no run exists at this revision, every declared cell's page state is
`NOT_RUN` as a disposition; the inspection output and threshold fields are
declared empty in the template and are not fabricated.

## 7. Observed stop reason (a token cap disqualifies decode posting)

Every sample records an observed `stop_reason` from this fixed set:

| `stop_reason` | Meaning | Posting rule |
| --- | --- | --- |
| `eos` | Real model EOS emitted, `finish_reason: stop` | Eligible for decode posting and an EOS quality claim |
| `stop-sequence` | A declared stop string or the template's end-of-turn fired | Eligible for decode posting; EOS claim only if the fixture expects it |
| `truncated-token-cap` | The run hit the maximum-token cap before a natural stop | **Disqualified from decode throughput.** Reported only under the distinct `truncated-token-cap` outcome; excluded from every decode percentile, median, target and claim; the quality claim is **invalid** |
| `cancelled` | Client cancellation | Excluded from decode posting |
| `timeout` | Wall-clock or engine timeout | Excluded from decode posting |
| `error` | Runtime error | Excluded; the cell records the error |

A cap-only stop is **never** accepted as EOS. Acceptance or throughput is never
presented as quality. The EOS fixtures (`S-1`, `S-2`, `S-3`, `S-6` per the WC
contracts) must reach real model EOS; any other stop on them is `FAIL`.

## 8. Per-model quality gate (separate from speed)

Quality gates run per model and quant against an **independent same-artifact
oracle** and are reported in a field separate from every speed figure. Draft
acceptance and throughput are never quality evidence. The gates and their
predeclared tolerances are the P0.1b workload contracts
([`../../product-evidence/workload-contracts.md`](../../product-evidence/workload-contracts.md)),
restated by row:

| Contract | Row | Model / quant label | Gate (predeclared) |
| --- | --- | --- | --- |
| WC-01 | M-01 | Qwen4-35B-A3B base | 100% exact deterministic tokens/stops/EOS on `C-DAILY-1` vs an independent same-artifact reference; logits tolerance `abs(d) <= 1e-3 + 1e-3*abs(ref)` and top-1 identical; task 6/6 on `S-6`; tools 20/20 on `T-20`; every EOS fixture reaches real model EOS |
| WC-02 | M-06 | Muse 1.5 30B variant 4 | 100% exact tokens/stops/EOS at 4k on `C-SECOND-1`; same logits tolerance; task 6/6; tool 20/20 where a template exists, else `NOT_APPLICABLE`; 30 min sustaining; zero cross-session leak |
| WC-03 | M-13 | Qwen3.8 2B Q6_K | 100% exact tokens/stops/EOS on `C-CAL-1` vs the independent CPU reference; same logits tolerance; task 6/6; tool 20/20 where applicable; real EOS |
| WC-04 | M-14 | Flash-Next 3-shard set A (mixed type) | 100% exact tokens/stops/EOS at 4k on `C-BEYOND-1`; same logits tolerance; task 6/6; tool 20/20 where applicable; real EOS |

A family with no declared tool template records `NOT_APPLICABLE`, never `PASS`.
A reference that is unavailable keeps the contract `NOT_RUN`, never `PASS`. No
H-DD threshold is a measurement; the H-DD routing is in
[`cell-matrix.md`](cell-matrix.md) Sec. 3.

## 9. Baseline: a reproduced same-cell measurement

- A baseline reference **is** a reproduced same-cell measurement: the same cell
  key (Sec. 3) produced by this project, recorded before the compared run
  (product-measurement-10).
- A figure reproduced from an upstream implementation is labelled
  **`reproduced upstream`** and carries exactly one evidence class; it is never
  mixed with an in-house baseline without that label. The label is a provenance
  label, not a fifth evidence class.
- Daily decode is defined against the matched owned Qwen4 baseline: median decode
  `>=` the baseline median at 8k and 32k, p10 `>= 90%` of the baseline p10, no
  TTFT regression. **No matched owned baseline exists at this revision**, so the
  daily absolute floor is `BLOCKED`, not invented. H-DD-04's `12 tok/s` median and
  `p10 >= 9 tok/s` are an early feasibility hypothesis only and are never the
  daily-driver target.

## 10. Non-comparable rule

A run is **non-comparable** and is excluded from every target and release gate
when any of the following holds:

1. the cell key or run manifest was absent before the first sample;
2. the manifest was edited after the first sample;
3. the observed model, quant, graph, context, feature state, backend/device,
   page state, build or input hash differs from the declared key;
4. cold and warm states are merged, or the page state is `unknown`;
5. the observed `stop_reason` is missing, or the sample count is below the
   declared minimum (underpowered), or a speed figure lacks its quality outcome;
6. the baseline or the target was chosen after the result.

A non-comparable run is recorded as such; it is not deleted and it is not retried
into a comparable result.

## 11. What this contract does not do

- It runs nothing and measures nothing; every declared cell is `NOT_RUN`.
- It does not admit any candidate as complete, fit, paired or usable.
- It does not ratify a contract-local tolerance, corpus, sample floor,
  performance number or candidate fit; those remain the P0.1b declarations,
  fixed here only by reference and unchanged.
- It does not tick a task box; the independent audit owns every tick.
- It does not name a host, username, private path, serial or topology detail; the
  cell class and the authorization reference (`O-REV-9`) are the environment
  identity.

## 12. Stop conditions (binding)

Per the brief, this slice **stops** and returns to P3.1a if a cell cannot name
model/quant/feature/page state or a quality gate, or if a baseline or target is
chosen after results. No cell in [`cell-matrix.md`](cell-matrix.md) is left
unnamed on those fields; every unresolved numeric value is recorded as
`BLOCKED: architect input`, not invented.
