# The SSD tier on the served path: what printed zero, why, and what changed (2027-01-01)

Recorded 2027-01-01 on `work/2027-01-01-ssd-tier-models`, based on
`origin/main` `6f528d3` plus this branch's commit `2d0f4f1`. It serves
`product-efficiency-14` (the SSD tier behind the RAM cache). It is not a P5
qualification row, adds no model claim and is not an independent audit.

Merged 2027-01-01 into `work/2027-01-01-qwen36-minicpm5-device` with the
model-workload record of the same date, so one reviewed change now carries the
tier's state word, the shared construction the two CPU-reference adapters use
(Qwen3.8 keeps its own, from the settings pair it validates) and the device rows
behind them. Where the two records met, the ids are cross-referenced below rather
than restated.

Public labels only: cell **`ada-cell-0`** (`sm_89`, 16 GiB) and the
**`fixtures-cell`** fixtures lane. No hostname, address, serial, UUID, absolute
path or store layout appears below.

Labels: **[measured]** a value a command printed; **[inspected]** a value read
from the tree or a host without a run.

The model rows themselves are recorded in the model-workload note
`gpu-model-workload-qwen36-minicpm5-2027-01-01.md` (in review on
`review/ssd-wiring-revert-59c53a82` at write time). This record covers the SSD
tier, and it carries the one model fact that note does not: the two target
adapters declare a CPU-reference backend and now refuse a device by name.

## 1. The zero that read as a measured tier

The earlier device record
([`docs/qa/2026-12-29-laptop-endpoint-generation.md`](../../../../docs/qa/2026-12-29-laptop-endpoint-generation.md),
Run 012) carries:

```text
placement-plan: gpu_bytes=0 ram_cache_budget_bytes=3682886860 ssd_backing_bytes=0 artifact_bytes=1595361536 window_bytes=4194304 reject_threshold_bytes=3682886860
```

That line has no statement about whether an SSD tier existed. Three different
facts were being read off the same zero:

1. **The tier is implemented.** `src/residency/ssd.rs` holds a file-backed
   tier with demotion, promotion, compaction and transfer counters;
   `src/residency/cache.rs:45` attaches it; `src/residency/stats.rs` prints
   `ssd_hits`, `ssd_hit_bytes`, `demoted_*`, `promoted_*`, `ssd_spilled_bytes`
   and `ssd_reread_bytes`. Library rows are non-zero when configured — PT-0045
   reports `ssd_hits=100 ssd_hit_bytes=660672`, PT-0047 `ssd_hits=16` with zero
   artifact bytes on a second pass. **Inspected**.
2. **The served path wires it only where the CUDA listener is.** The pair
   `RUSTILIO_CHAT_SSD_PATH` / `RUSTILIO_CHAT_SSD_BYTES` is read at
   `src/local_chat_api/settings.rs:137` and `:141`, validated together at
   `:194`, and attached at `src/local_chat_api/qwen35.rs:275`. The Qwen3.6 and
   MiniCPM5 listeners read through a cache built by
   `RangeCache::from_env()`, which never attaches an SSD tier. **Inspected**.
3. **The default is off, and the declared share is unimplemented.**
   `src/local_chat_api/settings.rs:182` defaults `ssd_path: None` and
   `ssd_bytes: 0`; no free-space query, default path or default ceiling exists
   anywhere in the tree, so the 50%-of-free-local-NVMe share that
   `residency-policy` names for this tier has no implementation. **Inspected**.

So the Run 012 zero is the honest output of a run that declared no tier — not a
wiring release and not a measured empty tier. What made it misread was the
absence of a state in the line.

## 2. What this branch changed

The plan declares the tier's state beside the figure it prints
(`src/residency/plan.rs`, `TierPlan::line`):

```text
placement-plan: … ram_cache_budget_bytes=1048576 ssd_backing_bytes=8388608 ssd_tier=enabled …
placement-plan: … ram_cache_budget_bytes=1048576 ssd_backing_bytes=0 ssd_tier=disabled …
```

**Measured** by
`a_configured_ssd_tier_declares_enabled_and_an_unconfigured_one_declares_disabled`
in `tests/residency_cache.rs`. A run that leaves the tier off can no longer be
quoted as evidence that it was on, and a run that configures it states the
ceiling it will spill into. The state word is derived once, in
`residency::ssd_tier_state`, and read by the plan line and by the two
CPU-reference listeners' readiness lines, so a plan printed before the backend
and a listener printed after it cannot disagree about the same run.

## 3. The two target adapters declare their backend

Neither Qwen3.6 nor the CPU arm of MiniCPM5 has a device backend:
`serve_verified_model` prepares `FileBackedQwen36` over `prepare_file_backed_cpu`,
and the CPU arm of `src/local_chat_api/minicpm5.rs` binds `crate::Cpu` (the CUDA
arm is `serve_verified_minicpm5_device`, a separate entry point the CLI selects
by the same trailing index). Nothing said so, so a run on a host with a GPU
present read as a device run. Both CPU listeners now accept the same trailing
device index as `serve-qwen35` and **refuse it by name**
(`src/local_chat_api/device.rs`):

```text
Qwen3.6 declares backend=cpu and has no device backend; device 0 refused
MiniCPM5 declares backend=cpu and has no device backend; device 0 refused
```

**Measured** by
`a_requested_device_is_refused_naming_the_declared_backend` and
`no_device_request_keeps_the_declared_listener`; the CLI wiring is
**inspected** at this head. `src/local_chat_api/device.rs` is the only path that
refuses a device index on a listener declaring no device backend: the
consolidation of this record with the model-workload record of the same date
found one implementation, not two, and kept it, so the refusal is declared once
and both CPU listeners call it. An absent ordinal for a real device arm is a
different refusal with a different owner (`minicpm5_device::absent_cell`).

## 4. Device numbers after the fix: NOT_RUN, with the blockers

No served device row was produced in this window. Blockers, in the order they
bite, each **measured**:

1. **No target artifact.** A whole-store inventory of `ada-cell-0` holds a
   Qwen3.6-family directory with its `tokenizer.json` and no weights, and no
   MiniCPM5 pack at any quant. The pinned packs are 22,853,663,008 B (Qwen3.6
   UD-Q4_K_XL) and 9,115,883,936 B (MiniCPM5 Q4_K_M). Nothing was downloaded;
   download is a separately approved action. Sec. 4.1 states the architecture-level
   inventory of both nodes.
2. **No device backend.** Sec. 3. Even with the pack staged, `serve-qwen36` and
   `serve-minicpm5` are host listeners that now say so.
3. **No engine binary can be built on the cell this revision.** `rustc`
   1.101.0 was killed by SIGSEGV repeatedly on `ada-cell-0` in this window —
   `pulp`, `rayon`, `gemm-c32`, `gemm-c64`, `tokenizers`, and once bare
   `rustc -vV` — while the same cell completed a debug build of this tree
   earlier in the window. An independent session recorded the same fault
   (F-MW-02) at the same cell. The fault is environmental and intermittent, not
   a defect in this branch, and no row was retried into green.

The tier is host-side: one `RangeCache`/`SsdTier` serves a CUDA run and a CPU
run alike. The missing device row is therefore a missing *artifact and binary*
row, not a missing GPU code path. Until it runs, this record claims no SSD
figure on a device, and the served-device SSD row stays `NOT_RUN`.

The row is otherwise ready on that cell: its store holds the Qwen3.8 2B Q6_K
control pack at the pinned 1,606,323,584 B and the pinned Qwen-family
`tokenizer.json` at 12,807,982 B `[measured size]`, so the served SSD row needs
no download — only a working `rustc` there `[inferred]`.

### 4.1 Architecture-level inventory of both nodes [measured]

Every GGUF in each node's model store was read for `general.architecture`, so the
answer does not depend on a file name. Qwen3.6's adapter binds only
`qwen35moe`; MiniCPM5's binds only `minicpm5_moe`.

| Node | Architectures present | `qwen35moe` | `minicpm5_moe` |
| --- | --- | --- | --- |
| `ada-cell-0` | `dflash`, `inkling2_loop`, `muse-glimmer`, `clip`, `qwen4exp`, `gemma3`, `bienenelfe1`, `bailingmoe3` | none | none |
| `fixtures-cell` (fixtures lane, store prefixes A and B) | `dflash`, `qwen35`, `qwen4exp`, `llama`, `gemma4`, `nemotron_h_moe`, `bailingmoe3`, `mistral3` | none | none |

Two Qwen-family artifacts are present and are the *wrong* models, not
substitutes: `qwen35` (Qwen3.8 27B Q4_K_M, 17,106,775,008 B) and `qwen4exp`
(the Qwen4 35B family). An adapter refuses either by architecture or by the
whole-file identity pin, whichever it reaches first, and neither was served.


## 5. Findings registered here

| Id | Finding | State | Owner | Resolution criteria |
| --- | --- | --- | --- | --- |
| F-SSD-01 | The SSD tier's declared share (50% of free local NVMe at session start) is unimplemented; the tier is operator-declared and off by default. | **OPEN** — not fixed here and not fixed anywhere in the tree | residency owner | Either a default path and ceiling are derived at session start — which needs a free-space query the tree does not have, so a production dependency or an accepted process-level probe — or the requirement is amended to state the tier is operator-declared. The plan prints the state in both cases, as it now does. |
| F-SSD-02 | The served cache attached no SSD tier outside the CUDA listener, so a non-CUDA served run could not reach the tier at all. | **FIXED in code at `8de4399b`** — one construction site, a behavioural test of the declaration rule and the environment read, and a source-scan test of the two adapter call sites; the device row that would print a non-zero `ssd_backing_bytes` stays `NOT_RUN` under F-MW-02 | residency owner | One construction site that the two CPU-reference adapters use, with a named test. Met by `residency::served_cache`/`served_cache_from`: `the_served_cache_attaches_the_declared_ssd_tier`, `the_served_boundary_refuses_a_half_declared_pair` and the environment test `tests/served_cache_env.rs` call the listeners' own construction, and `both_cpu_reference_adapters_build_their_cache_through_the_one_construction` scans the two call sites after the review experiment `47b9f74c` showed the first test alone still passes with both reverted. The device half is the reason the state is worded as code-fixed rather than FIXED bare. |
| F-SSD-03 | The earlier device record's `ssd_backing_bytes=0` carried no state and read as a measured tier. | **FIXED** for the plan line; the device row stays `NOT_RUN` | residency owner | Fixed here for the plan line. The device row stays NOT_RUN until F-MW-02 and the artifact rows clear. |

F-SSD-02 is the same finding the model-workload record of the same date raised as
F-MW-05 from the served-model side: the tier was reachable only from the Qwen3.8
listener. F-SSD-02 is the canonical id — the tier is the residency owner's
subject — and F-MW-05 is kept as an alias row there with no separate state, so
the same defect is not tracked twice. F-SSD-03 is the record-side half of the
same zero: F-MW-05 names the missing wiring, F-SSD-03 names the state the plan
failed to print. F-SSD-01 stands alone and is the one finding here that no code
on this branch claims to have closed.

## 6. Gate lines

| Gate | Line | rc |
| --- | --- | --- |
| nvdriver run-start identity | `PASS nvdriver master 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1 up to date` | 0 |
| nvdriver at handoff, re-run after upstream advanced twice | `PASS nvdriver master 1ddc7e85a6ca02a825656b62ff50ded3c37d807d advanced from 77ba2d90908408b62dae0ad0d92d4a3f561e78b9`, then `PASS nvdriver master 1ddc7e85a6ca02a825656b62ff50ded3c37d807d verified` | 0 |
| Release cadence (`scripts/check-release.py`) | `PASS count=3 limit=5 remaining=2 latest=v0.1.0-alpha.83` | 0 |
| CPU gates (`gates.yml`, this branch) | `NOT_RUN` — both runners report `offline` | 2 |
| Device build on `ada-cell-0` | `NOT_RUN` — `rustc` SIGSEGV (F-MW-02) | 2 |
| Served device row | `NOT_RUN` — no target artifact, no device backend | 2 |

### 6.1 The CPU gate did not run, and this branch is therefore unverified

`gh api .../actions/runners` reports both `rustilio-ci-2` and `rustilio-ci-3`
`offline` for the whole of this window, so the `gates.yml` run for this branch's
tip stayed queued and never executed. Bring a runner back, re-run
`gh workflow run gates.yml --ref work/2027-01-01-ssd-tier-models` and replace this
section with its report lines before this branch is treated as green. No local
cargo build or test was run, per the standing rule; the change is
**uncompiled and unverified** until that run exists.

The merged tip (`work/2027-01-01-qwen36-minicpm5-device`) has the same lane state
for the same reason, recorded once in the model-workload record's gate section
rather than twice: both runners offline, every dispatch queued and superseded.

## 7. Correction to this record's own F-SSD-02 state word

The finding above read `FIXED` when this record was written. It now reads
code-fixed with the device row `NOT_RUN`, so the two records that carry the same
wire (here and F-MW-05 in the model-workload record) cannot show one finding in
two states. The code half is met and its coverage is stated at what it is there:
two behavioural tests over the listeners' construction and the environment read,
and a source scan over the two call sites.
