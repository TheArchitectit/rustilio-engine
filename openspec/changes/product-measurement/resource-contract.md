# Resource contract - P3.2a (algebra and closure)

**Status:** P3.2a working record; documentation only. No allocator, loader or
runtime exists for this contract, and no model was loaded, read or run. This is
the *written algebra, admission contract and fail-before-allocation rule* that
P1.2, P4.1, P4.2 and P2 consume. It records no measurement and makes no fit,
support, quality or performance claim. Independent audit not yet performed. No
task box is ticked by this file.

**Package:** `product-measurement` under `local-inference-2026`.
**Slice:** SL-0011 (P3.2a). **Owned requirements:** product-measurement-03,
product-measurement-11, product-measurement-12. **Owned tasks:** 2.1, 2.2, 2.3,
2.4, 2.5, 2.7.
**Entry dependency:** SL-0002 (P0.1b), accepted at integration
`87b52e4873914743192588f0c2b6be2e1fe49a1e`. This contract consumes the portfolio
manifest identity tuple (hardlink/inode dedupe) and the predeclared workload
classes; it restates no identity of its own.
**Inputs (read at `87b52e4`):**
[`../product-evidence/portfolio-manifest.md`](../product-evidence/portfolio-manifest.md),
[`../product-evidence/workload-contracts.md`](../product-evidence/workload-contracts.md),
[`../product-evidence/decisions.md`](../product-evidence/decisions.md),
[`../local-inference-2026/design.md`](../local-inference-2026/design.md) (the
ratified hardware envelope and the H-DD-01..12 yardsticks), and
[`specs/resource-accounting/spec.md`](specs/resource-accounting/spec.md).

**Evidence vocabulary (O-REV-4).** Exactly `measured`, `inspected`, `inferred`,
`unverified`. `NOT_RUN` is a gate disposition, never an evidence class. Every
figure below carries one class and, where it is a paper input, its margin.

---

## 1. Scope and authority

This document is the **resource contract**. It defines, for each physical tier
(GPU, RAM, SSD) and each declared long-context step:

- a usable **budget** and a **demand** algebra;
- the **weights** term as physical resident bytes per pool, with hardlink dedupe;
- the **state** terms (KV, recurrent/SSM, sliding-window, repeat/engram,
  nextn/draft), **scratch**, **read-ahead** and **output** terms;
- the **closure** check and the **limiting term** report;
- **fail-before-allocation** on unknown or over-budget demand; and
- the **partial-set reject**.

**What it does not do.** It does not ratify D-LI-04 (the admission and
context-tier decision), D-LI-05 (GPU host, window and safety) or any other owner
decision. The admission/context *unit* is recorded here (Sec. 8); its ratification is
an owner act recorded outside this slice. It does not populate any observed
capacity (Sec. 2, budget worksheet). It changes no H-DD value: the H-DD-01..12
yardsticks and the hardware envelope are the ratified inputs, used as declared.

## 2. The two evidence classes

The contract has exactly two classes of input, and they never mix.

| Class | Applies to | Usable capacity | Rule |
| --- | --- | --- | --- |
| **R - real measurement cell** | a cell run on an approved device under O-REV-9 | **observed**, not nameplate | `usable = observed free capacity after observed reserves`; release only when every term is measured; a missing term refuses. |
| **D - docs-only exercise** | a paper fit/overcommit case with no hardware | **nameplate-plus-margin**, never observed | `usable = nameplate - reserve`, reserve stated as a margin; every paper input carries its margin; no observed capacity is claimed. |

At this revision **no Class R row is populated**: there is no approved GPU host
or window (D-LI-05 undecided) and P3.2a is docs-only. Every real-cell budget row
in the budget worksheet is `NOT_RUN` with a named blocker, owner and expiry. The worked numbers in this slice are Class D except the measured
identity facts (the manifest `st_size` and identity tuples); the rest are
labelled `inferred`
arithmetic over inspected/measured inputs.

This two-class split responds to finding P3.2-01 (a docs-only exercise must not
require observed capacity) under owner ruling O-REV-3, and pins demand to
physical resident bytes per finding P3.2-02 under requirement
product-measurement-11. It closes neither finding by itself; the independent
audit disposes of them.

## 3. Capacity envelope and the budget equation

Per tier: **`budget_tier = usable_capacity_tier - reserves_tier`**.

The ratified hardware envelope is one 16 GiB discrete GPU, 64 GiB host RAM and
local NVMe, with the model's declared context tier
(`../local-inference-2026/design.md`, "Hypothesised envelope"; ratified by D-LI-01
in `../product-evidence/decisions.md` Sec. 2). The **measured cell** is the 16 GiB Ada
product-qualification cell of O-REV-9; the Pascal research-control cell is a
separate cell and is never cross-credited (D-REV-3).

### 3.1 Class D (docs-only) capacity - nameplate-plus-margin

| Tier | Nameplate | Reserve (margin) | Usable budget | Tie to a ratified threshold | Class |
| --- | --- | --- | --- | --- | --- |
| GPU | 16 GiB = 17,179,869,184 B | 1 GiB = 1,073,741,824 B (6.25%) | 15.0 GiB = 16,106,127,360 B | H-DD-01 GPU peak `<= 15.0 GiB` | nameplate `inspected`; reserve `inferred`; usable `inspected` |
| RAM | 64 GiB = 68,719,476,736 B | 12 GiB = 12,884,901,888 B (18.75%) | 52 GiB = 55,834,574,848 B | H-DD-01 host RSS `<= 52 GiB` | nameplate `inspected`; reserve `inferred`; usable `inspected` |
| RAM tiered cache | 64 GiB = 68,719,476,736 B | 10% = 6,871,947,674 B (6.4 GiB) kept for the OS and other processes | 57.6 GiB = 61,847,529,062 B, and never above the H-DD-01 headroom | D-LI-12 (2026-12-29) | share by owner ruling; the cache is engine memory and H-DD-01 still binds |
| SSD | observed free local NVMe at session start | 50% of observed free, kept for the OS, the artifact and other users | 50% of observed free local NVMe | D-LI-12 (2026-12-29) | share by owner ruling `inspected`; capacity `unverified` until observed on a cell |

The GPU and RAM reserves are *derived* so the usable budget equals the ratified
H-DD-01 peak/RSS ceilings: `16 - 15 = 1 GiB` and `64 - 52 = 12 GiB`. They are a
statement of the ratified envelope, not a measured reserve. The tiered-cache
shares in the last two rows are the owner ruling of D-LI-12
([decisions](../product-evidence/decisions.md) Sec. 12): 90% of host RAM to the
cache, 50% of observed free local NVMe to the cache. They are capacity shares,
not reservations: the RAM cache is engine memory, so its budget is the smaller
of the 90% share and the H-DD-01 headroom, a placement plan never counts cache
or SSD bytes as resident, and the SSD figure is still not observed until a cell
reports it. A SSD staging
demand in the worked cases stays bounded by backing-file bytes (Sec. 5).

### 3.2 Class R (real cell) capacity - observed

For a real cell, `usable` and `reserves` are observed on the approved cell, and
the row names the cell class and O-REV-9 with no host identifier (D-REV-1,
O-REV-9). The worksheet template is fixed (budget worksheet Sec. 2); every row is
`NOT_RUN` at this revision with owner `architect`, expiry `2027-03-31`, blocker
`D-LI-05 (GPU host, window and safety undecided)`.

## 4. Demand algebra

Demand is **peak physical resident bytes per pool**, evaluated at every declared
long-context step `s`:

```
D_tier(s) = W_tier
          + KV(s)        attention key/value, request-owned, grows with tokens
          + REC          recurrent/SSM state, fixed per sequence
          + SWA(s)       sliding-window attention, capped at the window
          + ENG          repeat-entry / engram tables (model state)
          + NEXTN        nextn / draft / speculation state
          + S_tier       operator scratch
          + RA_tier(s)   read-ahead window
          + O_tier(s)    output buffers (logits / emitted-token buffers)
          + SAFE_tier    declared safety margin
```

`P_tier = max over declared steps s of D_tier(s)` is the **peak physical resident
demand** for the tier. The plan closes iff `P_tier <= budget_tier` for every tier
**and** every term is known (Sec. 7).

**Physical versus logical (product-measurement-11).** Demand is the physical
figure. **Logical referenced bytes** - the sum of every region a request refers
to, including duplicate references and hardlink aliases - are recorded *beside*
the physical figure and are **never** substituted for demand or capacity. A
logical figure may exceed the physical figure (aliases, sharing); it may equal it
only when there is no duplication. Summing logical figures to "fit" a budget is
the exact error the requirement forbids (worked case W1).

**Per-pool, not per-model.** Each physical pool is checked on its own. Overlapping
virtual mappings are not capacity, and two pools' usable bytes are never added to
make one budget (a shared CPU/GPU pool, if ever claimed, would need one combined
observed budget; none is claimed here).

## 5. Weights term and hardlink dedupe

The weights term `W_tier` is **each pool's physical resident weight bytes**: the
resident portion of every backing-file copy **and replica** in that pool, not the
apparent or on-disk size.

- **Storage accounting** dedupes hardlink aliases by `(dev, ino)`: N names on one
  inode are one backing file, counted once.
- **Runtime accounting** charges every live resident copy in its own pool: a host
  staging copy and a GPU device replica are two charges even though they share one
  backing file. A hardlink is not a free copy in memory, and it is not two reads.
- A same-size different-inode asset is a **different** backing file (portfolio
  manifest M-03/M-04 are byte-identical replicas on distinct inodes; both are
  charged).

Worked case W1 applies this to Qwen4 (M-01): one 38,576,714,016 B backing file
with three names on one inode, plus separate charges for any device replica.

## 6. Long-context step schedule

The demand is evaluated at the declared context steps, never once at a head value:

| Workload class | Declared context floor / ceiling | Steps evaluated |
| --- | --- | --- |
| WC-01 (Qwen4, daily) | 8,192 / 32,768 (declared 1,048,576 is not usable-context evidence) | 8,192 and 32,768 |
| WC-02 (Muse, second graph) | 4,096 / 4,096 | 4,096 |
| WC-03 (Qwen3.8 2B, calibration) | 2,048 / 4,096 | 2,048 and 4,096 |
| WC-04 (Flash-Next, beyond memory) | 4,096 / 4,096 | 4,096 |

**Shape per state type** (this is the step schedule's *structure*, not a byte
measurement):

- `KV(s)` for attention blocks grows with tokens up to the context ceiling (or the
  window, if bounded); it is the term that makes the ceiling the usual peak.
- `SWA(s)` is capped at the sliding window (WC-02 window 2,048), so it stops
  growing once `s >= window`; where a class declares no window, `SWA` is zero for
  it and is not inferred.
- `REC` (recurrent/SSM) is a fixed per-sequence state; it does not grow with
  context.
- `ENG` and `NEXTN` are model/draft state; `ENG` is fixed by the loaded tables and
  `NEXTN` is bounded by the draft depth. A missing engram table makes `ENG`
  **unknown** (Sec. 7), not zero.
- `S`, `RA`, `O` are re-evaluated per step; `RA(s)` is the read-ahead window at
  that step.

For a hybrid like Qwen4 (30 SSM blocks + attention blocks), the peak is expected
at the ceiling in the attention blocks' `KV`; the SSM `REC` is flat. The exact
per-token `KV`/`REC` bytes are **not** computed here: they are P1.2 graph-state
work and are explicitly unknown until then (demand worksheet). The schedule fixes
*where* the peak is searched, not a number.

## 7. Closure, fail-before-allocation and the partial-set reject

**Closure (fail-closed).** For each tier and each declared step:

1. If **any** required term is unknown, or cannot be measured, the plan is
   **refused before any bytes are committed**, naming the tier, the step and the
   unknown term. A missing counter or table is never read as zero.
2. If `P_tier > budget_tier`, the plan is **refused before any bytes are
   committed**, naming the tier, the step and the **limiting term** (the term
   nearest its budget or over it).
3. Otherwise the plan is accepted with per-tier occupancy and the limiting term
   recorded.

No silent spill, precision change, context cut, partial model or fallback is
permitted. An accepted plan records, per tier, the occupancy and the limiting
term; a refused plan records the tier, step and limiting/unknown term.

**Partial-set reject.** A partial identity (e.g. the DeepSeek 2-of-5 fragment,
shards 1-3 absent) is rejected at the **identity/completeness** stage, *before*
any budget arithmetic, because it is not a base: demand for a non-model is
undefined. A partial set never reaches closure, and no size match, alias,
filename or later result promotes it (portfolio manifest Sec. 5-Sec. 6; rejected-assets
Sec. 1). This is the "partial-set reject" and the "partial 2/5 reject" (worked case
W6).

**Boundary.** Closure is inclusive: `P_tier == budget_tier` is accepted (zero
headroom, limiting term recorded); `P_tier == budget_tier + 1 B` is refused
(worked case W3).

## 8. Admission and context-tier unit (D-LI-04 status)

The contract records the **admission/context unit** the downstream serving path
consumes: a request is admitted against the per-tier closure at a declared context
tier of **4,096 / 8,192 / 32,768 tokens**, with **8,192 primary** and **32,768
stress** as the declared unit. This is the unit P2 (P2.1/P2.2) consumes.

**D-LI-04 is an owner decision and is NOT ratified here.** The operating
documents disagree in wording: `local-inference-2026/sprint-plan.md` says the
admission/context tier is "recorded inside P3.2a (task 7.6)", while
`product-evidence/decisions.md` Sec. 5 lists D-LI-04 among the decisions this record
does not ratify, and the sprint-plan decision table gives its default as "No
admission contract; P2 stays not run". Resolution used here: **P3.2a records the
unit (8k primary / 32k stress) but does not ratify D-LI-04**; the ratification
stays an owner act, and P2 remains gated on it. This is written up as a finding
in the audit note so the owner can dispose of it; it does not stop the P3.2a
contract, which is a declaration, not the P2 gate.

## 9. Counter hooks for P3.2b (not the counter schema)

The counter **schema** (physical/logical bytes per tier, bytes read, bank/page
hit-miss, peak and steady occupancy, observation point) is P3.2b work
(task 2.6, owned by SL-0012). This contract only fixes the **hooks** the counters
must map onto, so P3.2b can bind each counter to a term:

- every term in Sec. 4 must have a named observation point (where it is sampled);
- physical and logical bytes are reported side by side and never merged;
- a missing counter rejects a snapshot instead of reading zero;
- peak and steady occupancy name the step at which they are observed.

## 10. Term-source table (every term has a source)

| Term | Source class | Source / owner | Notes |
| --- | --- | --- | --- |
| GPU/RAM capacity (Class D) | `inspected` | ratified envelope + H-DD-01 (D-LI-01) | nameplate-plus-margin; not observed |
| Tiered-cache shares (RAM 90%, SSD 50% of free) | ruling `inspected`; capacity `unverified` | D-LI-12 ([decisions](../product-evidence/decisions.md) Sec. 12; owner, 2026-12-29) | shares declared; no capacity observed; never counted as resident |
| Capacity (Class R) | `measured` (required) | O-REV-9 cell, D-LI-05 (owner) | `NOT_RUN` now |
| `W_tier` | `measured` | portfolio manifest M-01..M-16 (P0.1b) | backing bytes; residency per pool is P1.2/P4.2 |
| `KV(s)`, `REC`, `SWA(s)`, `ENG`, `NEXTN` | `unverified` (unknown) | P1.2 graph state (model-integration; expiry `2027-03-31`) | real bytes unknown until P1.2; engram `ENG` unknown where `engram_embd` absent |
| `S_tier` (scratch) | `unverified` (unknown) | P4.1 (efficiency; expiry `2027-03-31`) | |
| `RA_tier(s)` (read-ahead) | `unverified` (unknown) | P4.2 (efficiency; expiry `2027-03-31`) | |
| `O_tier(s)` (outputs) | `unverified` (unknown) | P1.2 engine buffers (model-integration; expiry `2027-03-31`) | |
| `SAFE_tier` | declared margin | this contract | an explicit safety term, never implicit |
| Worked-case sums | `inferred` | this contract | arithmetic over the above; not a measurement |

## 11. What this contract does not establish

- No observed capacity, no measured demand, no fit, support, quality or
  performance result. Every real-cell row is `NOT_RUN`.
- No H-DD value is a measurement; H-DD-04 remains a feasibility hypothesis only.
- No ratification of D-LI-04 or D-LI-05; no GPU host, window or device action.
- No completeness, fit, pairing or usable-context claim for any manifest row.
- No task box is ticked by this file; the independent audit owns ticks.
