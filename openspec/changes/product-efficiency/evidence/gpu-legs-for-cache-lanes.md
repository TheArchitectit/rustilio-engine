# GPU legs for the cache lanes: PT-0046, PT-0047, PT-0048

Recorded 2026-12-31. This record maps the device evidence that now exists to the
three cache partitions that were accepted before that evidence was required. It
is **corroboration, not a re-acceptance**: every one of the three acceptances
predates the tested-before-done rule, so the rule does not bind them and nothing
here is retroactively red. It makes no qualification, P5, speed, fit, quality or
support claim.

## Why this record exists, and why it changes no verdict

`scripts/slice_partitions.py` holds `EVIDENCE_RULE_FROM = "2026-12-31T23:04:00Z"`
and reads the acceptance event's own stamp against it. The three relevant
acceptances were recorded earlier than that boundary [measured,
`refs/claims/ledger`: `partitions/PT-004{6,7,8}.jsonl`]:

| Partition | Requirement | Accepted SHA | Acceptance stamp | Against the boundary | GPU evidence required at accept |
| --- | --- | --- | --- | --- | --- |
| PT-0046 | `product-efficiency-15` | `feeffac9c92e955169c36775e52de9871deed023` | 2026-12-31T20:15:36Z | 2 h 48 min before | no |
| PT-0047 | `product-efficiency-16` | `7590d56a9e2b0963be9039fbc0f9bc4294b3fead` | 2026-12-31T19:44:54Z | 3 h 19 min before | no |
| PT-0048 | `product-efficiency-17` | `4ff41bac5dffb76a60fb6282a24813643a45d8b0` | 2026-12-31T19:20:00Z | 3 h 44 min before | no |

All three accepted SHAs are ancestors of `origin/main` at `273976a6`
[measured, `git merge-base --is-ancestor`]. Each acceptance is grandfathered by
the rule's own boundary and stays PASS. This record adds the honest after-the-fact
leg; it does not re-review any of the three and does not move a task box or a
finding.

## Sources and the revision each number belongs to

Two evidence notes on `origin/main` `273976a6` carry every number cited here.
Nothing was re-run for this record; each value is quoted from the note that first
recorded it.

| Note | Run class | Revision the numbers belong to | Ancestor of `origin/main`? |
| --- | --- | --- | --- |
| `openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md` | supervised fixture-parity device-lane check | lane revisions `173c307`, `893366c`, `2c3c4fa`, `5db8740`, `e30e16d` | **yes**, all five [measured] |
| `openspec/changes/product-evidence/evidence/gpu-model-workload-2026-12-31.md` | model-workload, real open GGUF | code `9c4f4457ca85a0550873638b896ff95414479056` (workload rows' tree), runner `e42255b5247782b2f0b6302b195e024da505f0a6` | **no**, neither [measured] |

That last row is the most important honesty in this record and it is stated
plainly: the on-device cache facts were measured at a scratch integration tree
(`origin/main` `cd8ac694` with the fixture procedure and the request-id join lane
`173c307b` merged in), so the tree SHA is not published on `main`. The inputs are
main-line commits and `173c307` is an ancestor of `main`, but the device numbers
are attributable to `9c4f4457`, not to the accepted SHAs and not to `HEAD`. A
reader must not upgrade this to "measured at the accepted commit".

Conversely the battery's lane revisions are all ancestors of `main`, so the two
battery rows cited below are attachable to the main line at `e30e16d`.

## Correction to the standing summary of the battery

The battery column at `e30e16d` is **14 PASS rows of 19**, the remaining five
being `readiness.page-cache`, `live-lane.LQ-016`, `live-lane.LQ-018`,
`served.device-request` and `model-workload.gpu` [measured, battery note table;
counted from the table, not carried over]. The standing summary of this battery
circulates as "15 rows PASS"; the table holds 14 PASS rows, so the 15th was not
adopted here. Of the 14, `rows.residency-format` and `rows.request-id-join` are
**row-format
checks in the CUDA build that dispatch no device work** — the note states this
twice (table caption and "Scope of this row"). They prove the served row pair's
format, key order and join key; they prove nothing about a cache on a device. Any
mapping that lists them beside the real device rows without this caveat
over-reads them, so this record keeps them in their own class.

Two smaller conflations are corrected here. The battery note records its
`check-release.py` gate line from a full clone at `b72460b`
(`PASS count=3 limit=5 remaining=2 latest=v0.1.0-alpha.81`) and its local
tag-state finding from a clone at `d647dd8`; `d647dd8` is not where a battery row
was measured. And the battery's device is cell `pascal-control` (sm_61), which is
a **different cell** from the `ada-cell-0` (sm_89) run that carries the cache
facts. No row here is cross-credited between the two (D-REV-3).

## PT-0046 — per-tensor placement feeds the RAM and SSD tiers

Accepted at `feeffac9`, before the rule. The partition's own evidence
(`evidence/pt0046-placement.md`) is a CPU-only placement and row-parity result and
says so; its remaining-results section records a bounded device budget as NOT_RUN
on the device.

The device leg that now exists is the served run's own placement pair, printed
before any request [measured, `9c4f4457`, workload note]:

```
placement-plan: gpu_bytes=1543234560 gpu_scratch_bytes=8941600 ram_cache_budget_bytes=53687091200 ssd_backing_bytes=0 artifact_bytes=1595361536 window_bytes=4194304 …
placement-set: device_tensors=187 device_bytes=1543234560 streamed_tensors=0 streamed_bytes=0
```

- `device_tensors=187`, `device_bytes=1543234560`, `streamed_tensors=0` is the
  declared set actually derived and printed on the cell, on the served path.
- The aggregate matches the CPU number the partition already pinned: the accepted
  note records `gpu_bytes = 1 543 234 560` unbudgeted in
  `tests/placement_plan_bytes.rs` [measured, `feeffac9` tree]. The device and the
  CPU report the same byte sum, which is the placement-consistency property the
  partition's `device_weights_bytes` change was for.
- `window_bytes=4194304` on the plan is the declared cache window; the same
  4,194,304 appears as the bound on the request row below, so the two rows agree
  on one declared value.

Not corroborated on device: `streamed_tensors=0` means the on-device run exercised
only the all-device arm. The streamed arm, the budgeted prefix, and every refusal
case are CPU-side results at the accepted SHA, not device facts. A bounded device
budget (`RUSTILIO_DEVICE_WEIGHTS_BYTES` on the cell) is still NOT_RUN.

## PT-0047 — every served model reads through the tiered cache

Accepted at `7590d56a`, before the rule. Its note records the real-pack rows as
NOT_RUN with named owners: the Qwen3.6 35B pack and the MiniCPM5 pack both need
the pinned artifacts on a test cell, and the partition's own adapters are the CPU
test surfaces.

What the device run adds is the served read path of the *Qwen3.8* adapter — the
cache that PT-0045 landed and that this partition unified the rows around —
counting real reads on the cell [measured, `9c4f4457`, workload note]:

```
residency-request: scope=request req=chatcmpl-rustilio-<pid>-<clock>-<seq> hits=17 misses=7 hit_bytes=28560 miss_bytes=11760 bytes_read=29360128 fills=7 evictions=0 … window_bytes=4194304 read_ahead_bytes=29348368
residency: scope=cumulative hits=4688 misses=454 hit_bytes=1343740944 miss_bytes=201728624 bytes_read=1904214016 fills=454 evictions=0 used_bytes=230686720 budget_bytes=53687091200 window_bytes=4194304 … read_ahead_bytes=1702485392
```

- The request row is a real delta (`hits=17 misses=7`, `fills=7`,
  `bytes_read=29360128`) and the cumulative row is the process snapshot beside it,
  in the two-row shape this partition settled on.
- A second request answered with its own pair under its own id, and the cumulative
  totals rose by exactly its delta [measured, workload note prose].
- `workload.rows.pair` PASS is the row that asserts exactly two rows per request,
  and `workload.served.device-request` PASS is the row that asserts two real
  requests answered on the cell [measured, `9c4f4457`].

Not corroborated on device, stated plainly: the two adapters this partition
actually wired are **not executed on a device** — real Qwen3.6 35B and real
MiniCPM5 pack rows are NOT_RUN, unchanged from the accepted note. The device reads
above are the Qwen3.8 adapter over the same shared `CachedReader`/`RangeCache`
type and counter set; one adapter on one cell is not "every served model on
device". The SSD arm is also not on this run's path: the plan prints
`ssd_backing_bytes=0` and the request row prints `ssd_hits=0 ssd_hit_bytes=0`,
`demoted_ranges=0`, `promoted_bytes=0`, `ssd_spilled_bytes=0`, so the on-device
tier exercised is the RAM tier only.

## PT-0048 — per-request cache attribution and a bounded read-ahead

Accepted at `4ff41bac`, before the rule. Its note left two gaps that the device
leg now speaks to directly:

- `| Served attribution on the live lane with the pinned Q6_K pack | NOT_RUN |`
  — the device run is that live lane with the pinned artifact, identity-checked
  before any row (`workload.artifact-identity` PASS, model `qwen3.8-2b`, quant
  `Q6_K`, 1,606,323,584 bytes) [measured, `9c4f4457`].
- `| Per-request req join key on the residency row | OPEN |` — the join landed
  separately at `173c307` (ancestor of `main`) and is measured on the cell.

The attribution row, one request, id redacted to its shape as the note does
[measured, `9c4f4457`, workload note]:

```
residency-request: scope=request req=chatcmpl-rustilio-<pid>-<clock>-<seq> hits=17 misses=7 … window_bytes=4194304 read_ahead_bytes=29348368
```

- The request row carries the **real admitted id** and the cumulative row beside
  it carries **no `req=` key**, which is exactly the property
  `the_cumulative_row_is_unchanged_beside_the_request_row` pins in the unit suite.
  `workload.rows.pair` PASS asserts the two-row shape on the cell [measured].
- `read_ahead_bytes=29348368` beside the declared `window_bytes=4194304` is the
  bound-and-tail pair measured on a real request against the 1.5 GB artifact
  [measured]. The declared window is a per-fill bound, not a per-request byte
  ceiling: 7 fills at a 4 MiB window is 28 MiB of range read, and 29,348,368 B of
  tail plus the requested lengths reconciles with the 29,360,128 B read
  [inferred from the two figures on that row; the note states the row, not this
  arithmetic].
- The battery's `rows.residency-format` PASS at `e30e16d` (an ancestor of `main`)
  independently pins the same shape at a published revision: the request row ends
  with the declared keys and the cumulative row carries no `req` key — a
  **row-format** check, no device work.

Not corroborated on device: the read-ahead figure is a locality counter and says
nothing about latency, exactly as the accepted note states. Real-NVMe SSD
attribution stays NOT_RUN — `ssd_hits=0` on the run means the SSD arm was not
exercised. `workload.rows.head-resident` PASS is recorded with
`head_resident=-`, which the runner's own row text calls "`-` is a build without
the counter set, not a device fact" [measured, `scripts/run-gpu-workload.sh`
row `workload.rows.head-resident`]; it is not a residency measurement.

## GPU tests executed

Rows below are the ones the two notes record at the revisions named in them. This
record re-executed nothing; each row is quoted with its measured revision.

GPU tests executed:

- `workload.headroom` PASS (15,902 MiB free, at or above the 6,144 MiB floor) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `workload.artifact-identity` PASS (`model=qwen3.8-2b quant=Q6_K`) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `workload.tokenizer` PASS at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `live-lane.LQ-016` PASS (device prefill repeatable, 25.93 s) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `live-lane.LQ-018` FAIL (does not reproduce the reference) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `workload.served.device-request` PASS (two real requests, 200) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `workload.rows.pair` PASS (exactly two rows per request) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `workload.rows.head-resident` PASS (`head_resident=-`) at `9c4f4457` — `scripts/run-gpu-workload.sh`
- `rows.residency-format` PASS (row format; no device work) at `e30e16d` — `scripts/run-gpu-tests.sh`
- `rows.request-id-join` PASS (row format; no device work) at `e30e16d` — `scripts/run-gpu-tests.sh`

## What is NOT covered on device

| Gap | State | Basis |
| --- | --- | --- |
| Real-weight rows for the two other served models (Qwen3.6 35B, MiniCPM5) | NOT_RUN | accepted note `pt0047-qwen36-cache.md`; needs the pinned 22,853,663,008-byte and 9,115,883,936-byte packs; unchanged by this record |
| SSD tier on the device path | NOT_RUN | `ssd_backing_bytes=0`, `ssd_hits=0` on the only device run; PT-0045's SSD arm stays a CPU-side result |
| Bounded device budget on the cell | NOT_RUN | PT-0046 remaining results; the run used the unbudgeted all-device set (`streamed_tensors=0`) |
| Model correctness of the served row | NOT_RUN | `live-lane.LQ-018` FAIL on the cell; carried as F-MW-01 (OPEN) in the workload note |
| Ada cell's own oracle anchor | NOT_RUN, and the label is not on `main` | see below |
| Read-ahead as a latency statement | not claimed | the accepted note: a locality counter, not timing |
| Any cross-cell transfer | refused | battery cell `pascal-control` (sm_61) and run cell `ada-cell-0` (sm_89) never credit each other (D-REV-3) |

On the last-but-one row, and because it was in the brief: the `foreign` anchor
reading of the ada cell — the mechanism that says a differing digest on a
different libm fingerprint is a portability difference and not a model failure —
is recorded as **F-PT-0016-02**, which is **OPEN** and does not exist on
`origin/main`. It is on the unlanded partition branch
`origin/work/2027-01-01-pt-0049-48cde3795edd` [inspected, that branch's
`evidence/pt0049-engine-parity-class.md`]. Until that lands, the on-`main` record
of the ada cell is the plain `live-lane.LQ-018` FAIL and F-MW-01 OPEN, and this
record cites it that way rather than borrowing a label from an unlanded branch.
The same branch's note also points `gpu-model-workload-2026-12-31.md:56` at
F-PT-0016-02; the file on `main` does not carry that sentence yet.

## Verification of every cited number

Each value below was located in the named note at `273976a6`; nothing is restated
from memory. An unverified value would be listed as such — there are none.

| Value | Where it was found on `main` |
| --- | --- |
| `device_tensors=187 device_bytes=1543234560 streamed_tensors=0` | workload note, `placement-set` block |
| `placement-plan … gpu_bytes=1543234560 … ssd_backing_bytes=0 … window_bytes=4194304` | workload note, same block |
| `hits=17 misses=7 hit_bytes=28560 miss_bytes=11760 bytes_read=29360128 fills=7` | workload note, request row |
| `window_bytes=4194304 read_ahead_bytes=29348368` | workload note, request row tail |
| `hits=4688 misses=454 … bytes_read=1904214016 fills=454 … read_ahead_bytes=1702485392` | workload note, cumulative row |
| 14 PASS of 19 rows, five NOT_RUN named | battery note, row table and NOT_RUN section |
| `rows.residency-format` / `rows.request-id-join` are row-format, no device work | battery note, table caption and "Scope of this row" |
| code `9c4f4457…`, runner `e42255b5…`, no `main` ancestry | workload note revision table; `git merge-base --is-ancestor` returns non-zero |
| lane revisions `173c307`/`893366c`/`2c3c4fa`/`5db8740`/`e30e16d` are `main` ancestors | battery note revision table; `git merge-base --is-ancestor` returns zero |
| `gpu_bytes = 1 543 234 560` in the CPU placement test | `pt0046-placement.md`, `tests/placement_plan_bytes.rs` paragraph |
| real Qwen3.6 35B and MiniCPM5 pack rows NOT_RUN | `pt0047-qwen36-cache.md`, "Remaining gaps (NOT_RUN)" |
| served attribution NOT_RUN, join key OPEN | `pt0048-cache-attribution.md`, "Gaps and NOT_RUN" table |
| F-PT-0016-02 OPEN, not on `main` | `git grep` over `origin/main` finds nothing; present on `origin/work/2027-01-01-pt-0049-48cde3795edd` |

## What this record does and does not establish

Establishes: at the revisions named, the served path derived and printed the
declared placement set on a cell; a real open Q6_K artifact was read through the
RAM tier with counted hits, misses and fills and a measured read-ahead inside a
declared window; each request printed its own delta under the real admitted id
beside an unchanged cumulative row; and the two-row format is pinned at a
published revision.

Does not establish: that any of it holds at the accepted SHAs (the device tree is
a scratch revision), that every served model is exercised on a device, that the
SSD tier works on the device path, any correctness, speed, fit, quality or
support claim, any P5 or qualification row, or any cross-cell credit. The CPU
side stays the oracle, never a product backend or fallback.
