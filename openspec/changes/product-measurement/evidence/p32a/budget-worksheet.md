# P3.2a budget worksheet - per tier, two classes

**Status:** P3.2a working record; documentation only. Part of the resource
contract in [`../../resource-contract.md`](../../resource-contract.md). No
measurement; no model load, read or run; no device action. No task box is ticked.
**Slice:** SL-0011 (P3.2a). **Requirements:** product-measurement-03,
product-measurement-12.
**Recorded at:** `87b52e4873914743192588f0c2b6be2e1fe49a1e` (SL-0002 accepted).

Two classes, never mixed: **Class R** (real measurement cell) uses *observed*
usable capacity and reserves; **Class D** (docs-only exercise) uses *labelled
nameplate-plus-margin* inputs and never claims observed capacity
([resource-contract.md](../../resource-contract.md) Sec. 2). Every paper input in
Class D carries its margin.

---

## 1. Class D - docs-only exercise (nameplate-plus-margin)

`budget_tier = nameplate_tier - reserve_tier`; the reserve is the stated margin.
GPU and RAM usable budgets are pinned to the ratified H-DD-01 ceilings so the
exercise cannot drift from the yardstick.

| Tier | Nameplate | Reserve (margin) | Usable budget | Ratified tie | Class |
| --- | --- | --- | --- | --- | --- |
| GPU | 16 GiB (17,179,869,184 B) | 1 GiB (1,073,741,824 B), 6.25% | 15.0 GiB (16,106,127,360 B) | H-DD-01 GPU peak `<= 15.0 GiB` | inspected / inferred |
| RAM | 64 GiB (68,719,476,736 B) | 12 GiB (12,884,901,888 B), 18.75% | 52 GiB (55,834,574,848 B) | H-DD-01 host RSS `<= 52 GiB` | inspected / inferred |
| SSD | `BLOCKED: architect input` | not declared | not declared | none | unverified |

**Margin statement.** The GPU reserve is 6.25% of nameplate and the RAM reserve
is 18.75% of nameplate. Both are *derived* from the ratified H-DD-01 ceilings
(`16 - 15 = 1 GiB`; `64 - 52 = 12 GiB`) and are a restatement of the ratified
envelope, not a measured reserve. The SSD capacity is **not** in the ratified
envelope: it is `BLOCKED: architect input` and is used to accept nothing. SSD
staging demand in the worked cases is bounded by measured backing-file bytes,
which does not need an SSD capacity figure.

**No observed capacity is claimed.** These three rows are nameplate-plus-margin
inputs for a paper exercise (O-REV-3), full stop.

## 2. Class R - real measurement cell (observed, template)

For a real cell the usable budget and reserves are **observed** on the approved
16 GiB Ada product-qualification cell (O-REV-9), named by cell class with no host
identifier (D-REV-1). This worksheet fixes the columns; it populates no value at
this revision.

| Column | Meaning | Populated? |
| --- | --- | --- |
| Cell class | O-REV-9 cell class, no host id | `NOT_RUN` |
| Tier | GPU / RAM / SSD | - |
| Nameplate | vendor/OS-reported total | `NOT_RUN` |
| Observed reserves | driver/context/OS overhead observed on the cell | `NOT_RUN` |
| Observed usable | observed free capacity after the observed reserves | `NOT_RUN` |
| Observation point | where and when the observation was taken | `NOT_RUN` |

**Every Class R row is `NOT_RUN`.** Blocker `D-LI-05 (GPU host, window and safety
undecided)`; owner `architect`; expiry `2027-03-31`. A nameplate value is never
copied into a Class R row, and no `NOT_RUN` is reported as headroom.

## 3. What this worksheet does not establish

- No observed capacity, reserve or headroom; every Class R row is `NOT_RUN`.
- No fit, support, quality or performance result.
- Class D figures are nameplate-plus-margin exercise inputs, not measurements.
- No task box is ticked by this file.
