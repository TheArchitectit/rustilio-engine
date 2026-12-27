# P3.2a worked cases - fit, boundary, overcommit, unknown, partial, dedupe

**Status:** P3.2a working record; documentation only. Part of the resource
contract in [`../../resource-contract.md`](../../resource-contract.md). No
measurement; no model load, read or run; no device action. No task box is ticked.
**Slice:** SL-0011 (P3.2a). **Owned tasks exercised:** 2.1, 2.2, 2.3, 2.4, 2.5,
2.7. **Requirements:** product-measurement-03, product-measurement-11,
product-measurement-12.
**Recorded at:** `87b52e4873914743192588f0c2b6be2e1fe49a1e`.

Every case is **Class D** (docs-only exercise) except W1, which is measured
identity arithmetic, and W5/W6/W7, which reject on measured facts or identity.
The exercise cases use the ratified GPU usable budget of **15.0 GiB =
16,106,127,360 B** (H-DD-01) and a real measured weight term; the state, scratch,
read-ahead and output terms are **labelled exercise allowances**, each explicitly
not a measurement (their real values are P1.2/P4.1/P4.2 work). No case is a fit
result and none is called measured. Numbers are exact integers so a reviewer can
recompute each sum.

---

## W1 - Qwen4 38.58 GB, three hardlinks: dedupe (measured)

**Inputs (measured, portfolio manifest M-01 / decisions.md Sec. 4).** One backing
file, `len` 38,576,714,016 B, on one inode with three names (`nlink 3`);
identity tuple `(dev 66305, ino 18874418, ...)`, whole-file SHA-256 established
2026-12-27.

**Naive alias error (what the contract forbids).** Summing the three names as
three files gives `3 x 38,576,714,016 = 115,730,142,048 B = 107.782 GiB`. That is
a **logical/alias** figure. It is not storage, not demand and not capacity.

**Correct accounting.**

| Figure | Value | Meaning |
| --- | --- | --- |
| Storage (deduped by `(dev, ino)`) | 38,576,714,016 B = 35.927 GiB | one backing file; counted once |
| Host staging copy (if resident) | 38,576,714,016 B | one charge in the host pool |
| GPU device replica (if resident) | its resident bytes | a **separate** charge in the GPU pool |
| Logical referenced bytes | recorded beside, never used as demand | may exceed physical |

**Result.** The rule reproduces: three names collapse to one backing file for
storage; each live resident copy is charged once in its own pool; the three names
are not three allocations and not three reads. A hardlink is not a free copy in
memory. **Class: measured.**

## W2 - fit (Class D): M-13 at 4k on the GPU tier

**Inputs.** `budget_gpu = 15.0 GiB = 16,106,127,360 B`. `W = 1,606,323,584 B`
(M-13, measured). The remaining terms are labelled exercise allowances for a
4,096-token cell (not measured; their owners are named):

| Term | Allowance (B) | GiB | Source |
| --- | --- | --- | --- |
| `W` | 1,606,323,584 | 1.496 | measured (M-13) |
| `KV(4096)` | 2,147,483,648 | 2.000 | exercise allowance (real: P1.2) |
| `REC` | 536,870,912 | 0.500 | exercise allowance (real: P1.2) |
| `NEXTN` | 268,435,456 | 0.250 | exercise allowance (real: P1.2) |
| `S` | 1,073,741,824 | 1.000 | exercise allowance (real: P4.1) |
| `RA(4096)` | 536,870,912 | 0.500 | exercise allowance (real: P4.2) |
| `O(4096)` | 268,435,456 | 0.250 | exercise allowance (real: P1.2) |
| `SAFE` (5%) | 805,306,368 | 0.750 | declared margin |
| **`D_gpu(4096)`** | **7,243,468,160** | **6.746** | inferred sum |

**Check.** `D = 7,243,468,160 <= 16,106,127,360` -> **accepted**. Occupancy 44.97%
of the GPU budget; headroom `16,106,127,360 - 7,243,468,160 = 8,862,659,200 B`
(8.254 GiB). **Limiting term:** `KV(4096)` (the largest non-weight term).
**Class: inferred** (arithmetic over measured weights + labelled allowances).

## W3 - exact boundary (Class D): demand == budget, and +1 B

Using W2 with every term fixed except `KV(4096)`:

- Set `KV(4096) = 11,010,142,848 B` so that
  `D_gpu = 5,095,984,512 + 11,010,142,848 = 16,106,127,360 B` **exactly**.
  **Result: accepted** (closure is inclusive; limiting term `KV(4096)`; zero
  headroom recorded).
- Add one byte: `KV(4096) = 11,010,142,849 B` ->
  `D_gpu = 16,106,127,361 B = budget + 1 B`. **Result: refused before
  allocation**, naming tier GPU, step 4,096, limiting term `KV(4096)`.

**Class: inferred.** This proves the boundary is `<=`, not `<`.

## W4 - overcommit (Class D): demand > budget, limiting term named

Using W2 with `KV(4096) = 12 GiB = 12,884,901,888 B`:

`D_gpu = 5,095,984,512 + 12,884,901,888 = 17,980,886,400 B = 16.746 GiB`.

`17,980,886,400 > 16,106,127,360` -> **refused before allocation**. Names tier
**GPU**, step **4,096**, limiting term **`KV(4096)`** (over by
`1,874,759,040 B = 1.746 GiB`). No silent spill, precision change, context cut or
partial model. **Class: inferred.**

## W5 - unknown term (measured facts): M-16 engram refuses, never reads zero

**Inputs.** M-16 (DeepSeek-V4.1-Flash full 3-shard set, 116,838,698,912 B =
108.815 GiB measured) declares engram gate/kv present (334,397,440 B) but
**no `engram_embd` tables**; the manifest records "engram semantics blocked while
`engram_embd` is absent".

The `ENG` term is therefore **unknown**, not zero. A closure that needs `ENG`
is **refused before allocation**, naming tier GPU, step, and the unknown term
`ENG`. A missing table is never substituted by zero or by a nominal value.
**Class: inspected** (manifest fact) / **inferred** (refusal rule).

## W6 - partial 2-of-5 reject (identity stage, before budget)

**Inputs.** DeepSeek 5-shard set, only shards 4+5 present (two `engram_embd`
tables, 80,641,295,472 B + 80,643,503,412 B = 161,284,798,884 B); shards 1-3
absent; no dense trunk or attention stack (rejected-assets Sec. 1).

**Result.** Rejected at the **identity/completeness** stage. It is not a base, so
its demand is undefined and it never reaches budget arithmetic. No size match, no
filename, no later result promotes it. This is the "partial-set reject" and the
"partial 2/5 reject". **Class: inspected / measured** (shard lengths) +
**inferred** (reject).

## W7 - beyond-memory reject (Class D arithmetic over measured bytes): M-14

**Inputs.** M-14 (Flash-Next 3-shard set A) `W = 94,525,391,424 B = 88.034 GiB`
(measured). Usable budgets: GPU 15.0 GiB, RAM 52 GiB; combined usable
`15 + 52 = 67 GiB = 71,940,702,208 B`.

A **fully-resident** plan needs at least `W` resident in the pools *before* any
state term. `88.034 GiB > 52 GiB` (RAM), `> 15 GiB` (GPU) and
`88.034 GiB > 67 GiB` (combined usable). Even adding the two pools' usable bytes
(which the contract forbids - pools are separate) cannot hold it.

**Result: refused before allocation**, naming limiting term **`W`**, tier
GPU+RAM, step 4,096. The **tiered/streaming** 4k cell is the separate H-DD-10 /
P6.2b path and is `NOT_RUN`; it is not a fit claim here. **Class: inferred**
(arithmetic over measured bytes and ratified budgets).

## W8 - daily two-pool residual closure (Class D): where the daily model binds

This case does **not** choose a residency split (that is P4.2's plan). It gives
the exact **residual** the unknown state/scratch terms must fit, so P1.2/P4.1/P4.2
can close or refuse the daily cell.

**Inputs.** `W = 38,576,714,016 B = 35.927 GiB` (M-01, measured). GPU usable
15.0 GiB; RAM usable 52 GiB.

| Pool | If this pool holds... | Residual for state+scratch+read-ahead+output+safety | Limiting pool? |
| --- | --- | --- | --- |
| Host RAM | the full backing copy (35.927 GiB) | `52 - 35.927 = 16.073 GiB` | - |
| GPU | compute-resident weights `r` | `15.0 - r` GiB | **GPU binds first as `r` grows** |

**Result (closure condition, not a fit claim).** The daily cell closes iff

`KV(32k) + REC + SWA + ENG + NEXTN + S + RA(32k) + O(32k) + SAFE_
       <= min_gpu_residual  and  host non-weight <= 16.073 GiB`,

where the GPU non-weight terms must fit `15.0 - r` for whatever device-resident
weight replica `r` P4.2 plans. Because the GPU budget (15.0 GiB) is far smaller
than the full backing (35.927 GiB), the **GPU is the limiting pool** and the
daily cell cannot be declared fitting until the per-step `KV`/scratch are measured
by P1.2/P4.1. **Class: inferred** (residual arithmetic); the state terms stay
`unverified`.

---

## Case-to-required-test map

| Brief test | Case | Outcome |
| --- | --- | --- |
| fit | W2 | accepted; limiting term `KV` |
| exact boundary | W3 | `== budget` accepted; `+1 B` refused |
| overcommit | W4 | refused; tier/step/limiting term named |
| unknown term | W5 | refused; `ENG` never read as zero |
| partial 2/5 reject | W6 | rejected at identity stage |
| Qwen4 38.58 GB three-hardlink dedupe | W1 | deduped to one backing file; per-pool copies charged |
| every paper input carries its margin | W2-W4 | each allowance row states its margin/owner |
| logical bytes not used as demand | W1 | alias sum 107.782 GiB recorded as logical only |

## What these cases do not establish

- No measured fit, no observed capacity, no support, quality or performance
  result. Case outcomes are `accepted`/`refused` **rule** outcomes on paper.
- The allowances are exercise inputs, not measurements; the real state, scratch,
  read-ahead and output terms remain `unverified` until P1.2/P4.1/P4.2.
- No task box is ticked by this file.
