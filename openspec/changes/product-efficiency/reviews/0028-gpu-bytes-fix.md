# 0028 — `TierPlan::gpu_bytes` known/unknown: the fix, its counting rule and its slot

Status: **APPLIED ON A WORK BRANCH, AWAITING INDEPENDENT REVIEW.** Nothing is
tagged, authorized or pushed from here; no device, driver, model or release step
ran, and the proof ledger is not rebuilt. Sec. 5.1.1 corrects this record's own
drift count to the measured figure. Labels: **[inspected]** (quoted source),
**[measured]** (command beside it), **[arithmetic]** (computed from quoted
constants), **[declared]** (this record's own decision).

Artefacts:

| file | what it is |
| --- | --- |
| `0028-gpu-bytes-fix.patch` | the fix: 6 files modified, 1 added, 429 insertions, 20 deletions; sha256 `5ae62dcd414a23d1f61a444ab3b33e2763e4fb1c3fb99ea79c9f870371211a1d`, 585 lines |
| `0028-gpu-bytes-fix.md` | this record |
| `t0028/drift.py` | the row-drift reader the W-5 delta below is measured with |

`git apply --check` and `git apply` both exit 0 against a fresh copy of
`98102789aa6a020f0b871ad42c8e3c6f9e3625fa`, and the applied tree is byte-identical to the tree every check in Sec. 6
ran on (`diff -r`, clean) **[measured]**. A final `git apply --check` at the
landing head is still required, because the head will have moved (Sec. 5.2).

Answers `0025c-gpu-bytes-defect.md` point by point. Where the code disagreed with
its recommendation the disagreement is argued in place (Sec. 1.1, Sec. 4.4).

---

## 0. The measured base this patch was cut against

| fact | value | command |
| --- | --- | --- |
| HEAD | `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` | `git rev-parse HEAD` |
| branch | `work/2026-12-30-perf-resume` | `git branch --show-current` |
| worktree | clean | `git status --porcelain` (empty) |
| patch applies | `git apply --check` exit 0 | in a fresh copy of the tree at that sha |
| proof gate | `hash-drift (25)`, `145 proof failure(s)` (superseded, Sec. 5.1.1) | `openspec_proof_gate.py --root . --check` |
| implementation audit | `IMPL-MISSING 1, TEST-MISSING 220, UNCITED-BINDING 4, SCENARIO-UNBOUND 6, EVIDENCE-ONLY 99` | `implementation_audit.py --root .` |
| the pinned artifact's table | 335 tensors, 1 595 361 536 tensor bytes | `q35-tensor-classes.py models/Qwen3.8-2B-Q6_K.gguf` |

---

## 1. The change

### 1.1 What the code's own shape supports, and why it is not a three-argument `for_run`

`0025c` proposed `TierPlan::for_run(artifact_bytes, device_bytes, &cache)`. The
code supports the same distinction with one difference, and the difference is the
defect's own shape: `for_run` is the constructor for a caller that *cannot* see the
device set, and the product call site derives the set from an index it has. Two
device figures are declared, not one (weights and the peak scratch, Sec. 2.2), so the
patched form is

```rust
pub fn for_run(artifact_bytes: u64, cache: &RangeCache) -> Self   // gpu_bytes: None
pub fn with_device(self, weights_bytes: u64, scratch_bytes: u64) -> Self
```

and the one product call site reads

```rust
let plan = TierPlan::for_run(artifact_bytes, &cache.borrow()).with_device(
    device_weights_bytes(&index, crate::cuda::retains_packed_q6k()),
    crate::cuda::packed_call_scratch_bytes(QWEN35_VOCAB, WIDTH as u32),
);
println!("{}", plan.line());
```

Three reasons, all from the code rather than from preference:

1. **A four-argument constructor with two adjacent byte counts is unreadable at
   every call site**, and a `bool`-style overload is worse. The builder keeps
   `for_run`'s shape, so no caller is forced to invent a number to compile.
2. **The unknown state stays reachable.** `for_run` alone is a real state — the
   caller has an artifact and a cache budget and no device set — so the unknown
   is a constructor result, not a test-only literal. That is what makes the
   negative case (`gpu_bytes=-`) a fact the code can be in rather than a shape a
   test fakes.
3. **Two figures, two names.** Weights and the widest call's peak scratch are
   different quantities with different rules (Sec. 2.2), and `0025c` already says so;
   folding them into one argument would invite summing them at the call site and
   then printing a number neither field documents.

### 1.2 `Option<u64>`, and the crate's own precedent for it

`gpu_bytes` and `gpu_scratch_bytes` are now `Option<u64>` **[inspected: the patch]**:

```rust
    /// Weight bytes the plan places on the device, or `None` where the caller
    /// cannot derive the device set. `None` prints as `-`: a run that knows it
    /// holds no device weights prints `0`, and the two are never the same fact.
    pub gpu_bytes: Option<u64>,
```

This is not a new idea in this crate. `src/graph_state/admission.rs:31` already
carries "[o]ne demand term. **`Unknown` is a declared gap, not a zero**", with
`Term::Known(u64) | Term::Unknown(&'static str)` **[inspected]**. The plan field
and the demand term are the same distinction at two layers; `Option<u64>` is the
narrower of the two because a plan has nothing to say about *why* it does not
know, and the reason lives in the constructor's doc instead.

### 1.3 Where the printed forms already distinguish `0` from `-`

The campaign's row contract draws exactly this line, and the fix adopts it rather
than inventing one **[inspected: `next-window/0022-campaign-script.sh:241-247`]**:

```python
                    for key in ("launches", "syncs", "h2d_copies", "dtoh_copies",
                                "alloc_calls", "scratch_bytes", "reduction_scratch_bytes"):
                        value = row.get(key, "-")
                        if value not in ("0", "-"):
                            problems.append(
                                f"{number}: oracle row answers {key}={value}; a CPU row "
                                f"launches nothing (0 is true, - is unknown)")
```

So `0` is a measured true zero and `-` is unknown, and the plan line follows:
`gpu_bytes=-` / `gpu_scratch_bytes=-` when the set is undeclared, the number when
it is. `src/residency/mod.rs` gains one four-line renderer for it:

```rust
fn declared(value: Option<u64>) -> String {
    value.map_or_else(|| "-".to_owned(), |bytes| bytes.to_string())
}
```

**The line this changes** — before, at the pinned artifact **[inspected:
`docs/qa/2026-12-29-laptop-endpoint-generation.md:121`; format:
`src/residency/mod.rs:145` at `98102789aa6a020f0b871ad42c8e3c6f9e3625fa`]**:

```
placement-plan: gpu_bytes=0 ram_cache_budget_bytes=3682886860 ssd_backing_bytes=0 artifact_bytes=1595361536 window_bytes=4194304 reject_threshold_bytes=3682886860
```

after, with the same index and the same cache budget:

```
placement-plan: gpu_bytes=1543234560 gpu_scratch_bytes=8941600 ram_cache_budget_bytes=3682886860 ssd_backing_bytes=0 artifact_bytes=1595361536 window_bytes=4194304 reject_threshold_bytes=3682886860
```

The QA record is **not** edited: it is a measurement at the tree it names. It now
records the old format honestly, and this record is where the change of format is
accounted for.

`reject_threshold_bytes` **does** move, and the first version of this record was
wrong to say it did not (Sec. 1.4). It is the sum of the three tier budgets
`Route::admit` admits against, and the device set is one of them.

### 1.4 The two prerequisite fixes the residency record names

`docs/research/residency-enforcement-status.md` (cited by the earlier record as `b0a3403`; that short reference does not resolve in this repository's history and the document is not at that path at this revision, so it is not resolvable provenance) records the plan API
as declared-not-enforced and names two semantic defects to fix before any caller
is added. Both land in the same stack as this patch, one commit each, each with
its own test:

1. **The admission threshold must match `Route::admit`.** `for_run` set
   `reject_threshold_bytes` to the RAM budget alone while `admit` admits against
   GPU + RAM + SSD, so the rule that guards the route total was stricter than
   every arm beside it. It is now stated once, by `threshold_for(gpu, ram, ssd)`,
   and restated in `with_device` because the device set is one of its three
   terms. Scratch is not a tier budget and does not enter it. The regression is
   `the_plans_own_threshold_admits_the_device_set_it_declares`: the plan from
   `for_run(...).with_device(...)` admits the GPU placement it declares, and the
   same plan with the old RAM-only threshold refuses that exact route.
2. **The segment bounds must cover and sum to the artifact.** `assign_segments`
   refuses a zero-byte or over-artifact segment at the segment, and a set whose
   total is not the artifact with both figures; only then does the first-fit run.
   The regression is
   `the_segments_are_the_artifacts_own_bounds_or_the_set_is_refused`, on the
   pinned split `1 595 361 536 = 1 543 234 560 + 52 126 976`.

The record's third point, declaration-order first-fit, is **not** changed here and
stays open with the record.

---

## 2. The counting rule, stated so the number is reproducible

### 2.1 `gpu_bytes` — the weights

One set, one predicate:

> `gpu_bytes` = the sum of `nbytes` over every tensor `t` of the header index for
> which **`t.kind == Q6K`** and either **`t` is named `blk.<N>.<suffix>` with
> `N < BASE_LAYERS` (24)** or **`t` is the tied head `token_embd.weight`** — and
> `0` on a backend that does not retain packed Q6_K.

The predicate is the one the two preparation sites already share, not a tensor
list **[inspected]**:

- `src/packed_operators.rs:150-172` — `ProjectionStorage::PackedOrFile` prepares
  `t.kind() == crate::gguf::Kind::Q6K && backend.prepares_packed_q6k()` and keeps
  the result as `ProjectionWeights::Packed`, and it *fails closed* if the backend
  promised and returned nothing;
- `src/qwen35_head.rs:60-91` — `bind_resident` keeps the tied head on the same two
  tests;
- `src/packed_decoder.rs:360-370` — every base-block projection is prepared with
  `PackedOrFile`, and exactly base blocks 0..24 are prepared (`:336`).

The one assumption the predicate makes, stated rather than hidden: **every Q6_K
tensor of a base block is one of those projections.** Measured true for the pinned
artifact — its base-block Q6_K classes are exactly `ffn_{gate,up,down}`,
`attn_qkv`, `attn_gate`, `ssm_out`, `attn_{q,k,v,output}`, `ssm_{alpha,beta}`, and
nothing else (Sec. 2.3) — so the count is exact here and would over-count only on an
artifact that put Q6_K on a host-read tensor.

The new function, `src/packed_decoder.rs` **[inspected: the patch]**:

```rust
pub fn device_weights_bytes(index: &Index, retains_packed_q6k: bool) -> u64 {
    if !retains_packed_q6k {
        return 0;
    }
    let base_blocks = index.tensors.iter().filter_map(|(name, span)| {
        let layer: u32 = name.strip_prefix("blk.")?.split_once('.')?.0.parse().ok()?;
        (layer < BASE_LAYERS && span.kind() == Kind::Q6K).then_some(span.nbytes())
    });
    let tied_head = index
        .tensors
        .get("token_embd.weight")
        .filter(|span| span.kind() == Kind::Q6K)
        .map_or(0, TensorSpan::nbytes);
    base_blocks.fold(tied_head, u64::saturating_add)
}
```

The capability is a `bool` argument, not a backend reference, because the plan is
emitted **before the backend exists** (the ordering the struct promises). Cuda's
answer is now one predicate instead of a literal — `cuda::retains_packed_q6k()`,
which the `Backend` impl returns — so a plan cannot promise a device set the
backend does not keep.

### 2.2 `gpu_scratch_bytes` — the peak, beside the weights, never inside them

Scratch is allocated per call and dropped, so the honest aggregate is the peak of
the **widest** prepared call. In the product graph that is the tied head; no
projection call is live at the same time. The rule mirrors `Cuda::apply_packed`
(`src/cuda.rs:240-292`) **[inspected]**:

> `peak(rows, cols) = rows × min(cols/256, 32) × 4  +  rows × 4  +  cols  +  (cols/256) × 4`

partials + output row + quantized activation + scales. The head
(`rows = 248 320`, `cols = 2 048`, `blocks = 8`, `slices = 8`)
`[arithmetic]`:

| term | bytes |
| --- | --- |
| partials `248 320 × 8 × 4` | 7 946 240 |
| output `248 320 × 4` | 993 280 |
| activation q8 `2 048` + scales `8 × 4` | 2 080 |
| **peak** | **8 941 600** |

The widest projection (6 144 rows) is 223 264 B, four times smaller.

### 2.3 What does **not** count, and why

| left out | bytes | why |
| --- | --- | --- |
| `blk.24.nextn.eh_proj.weight` (Q6_K) | 6 881 280 | `BASE_LAYERS = 24`; physical block 24 is the MTP block and is never prepared |
| every F32 tensor: norms, `ssm_conv1d.weight`, `ssm_a`, `ssm_dt.bias` | 2 237 696 | `static_weights` and `final_norm` read them into host `Vec<f32>`; `prepare_first` (Resident storage) is not on this path |
| the KV cache | 0 device bytes | `Q4Kv` holds host-side blocks (`src/kv_cache.rs:283-286`) |
| the RAM tier, in full | — | a host figure; `ram_budget_bytes` is its own field and its own tier |

Resident weights `[arithmetic, from the class table]`:

| class | n | bytes |
| --- | --- | --- |
| `blk.N.ffn_down.weight` | 24 | 247 726 080 |
| `blk.N.ffn_gate.weight` | 24 | 247 726 080 |
| `blk.N.ffn_up.weight` | 24 | 247 726 080 |
| `blk.N.attn_qkv.weight` | 18 | 185 794 560 |
| `blk.N.attn_gate.weight` | 18 | 61 931 520 |
| `blk.N.ssm_out.weight` | 18 | 61 931 520 |
| `blk.N.attn_q.weight` | 6 | 41 287 680 |
| `blk.N.attn_output.weight` | 6 | 20 643 840 |
| `blk.N.attn_k.weight` | 6 | 5 160 960 |
| `blk.N.attn_v.weight` | 6 | 5 160 960 |
| `blk.N.ssm_alpha.weight` | 18 | 483 840 |
| `blk.N.ssm_beta.weight` | 18 | 483 840 |
| **base blocks 0..23** | | **1 126 056 960** |
| `token_embd.weight` (tied head) | 1 | **417 177 600** |
| **gpu_bytes** | | **1 543 234 560** |
| `gpu_scratch_bytes` (peak) | | **8 941 600** |
| **device footprint at serve time** | | **1 552 176 160** ≈ 1.4455 GiB |

Reproduce with `python3 next-window/q35-tensor-classes.py models/Qwen3.8-2B-Q6_K.gguf`
(header and tensor directory only) and the two rules above; the patch's own tests
re-derive both numbers from a table built in the test (Sec. 4.1).

---

## 3. `RouteAdmission::admit` — the budget consequence

### 3.1 The behaviour the fix changes, quoted

At `98102789aa6a020f0b871ad42c8e3c6f9e3625fa`, `src/residency/route.rs:693-709` **[inspected]**:

```rust
        for tier in [Tier::Gpu, Tier::Ram, Tier::Ssd] {
            let planned = self.route.tier_bytes(tier);
            let budget = match tier {
                Tier::Gpu => plan.gpu_bytes,
                Tier::Ram => plan.ram_budget_bytes,
                Tier::Ssd => plan.ssd_backing_bytes,
            };
            if planned > budget {
                return Err(BudgetError::BudgetExhausted {
                    tier, requested_bytes: planned, live_bytes: 0, budget_bytes: budget,
                });
            }
        }
```

With `gpu_bytes` pinned to `0`, the GPU arm read `planned > 0` for **any** route
with a device segment, so every device placement was refused with
`budget exhausted on gpu: requested <n> B with 0 B live against a 0 B budget` —
a structural refusal, not a measurement. `TierLedger::from_plan`
(`:512-521`) had the same zero as the tier's budget.

### 3.2 The patched semantics

- **Known** (`Some(weights)`): the GPU tier is a budget like the other two. A
  route whose GPU segments fit admits; one over the declared set is refused naming
  the tier and carrying the real budget in the error.
- **Unknown** (`None`): the tier declares **no** bytes, so a device placement is
  refused against budget 0 — an unknown budget is never read as an unlimited one.
  `TierLedger::from_plan` reads the same `unwrap_or(0)`, so the pre-allocation
  check and the running ledger cannot disagree about an unknown tier.
- **Unchanged**: `reject_threshold_bytes` and the route-total arm; the RAM and SSD
  arms; and `RouteAdmission.gpu_bytes`, which stays the **route's** planned device
  bytes (`route.tier_bytes(Tier::Gpu)`) and never the budget.

The one thing the patch does not do, deliberately: it does not make an unknown
budget admit anything. Fail-closed on an unknown is the same choice
`cache_budget_bytes` makes when `/proc/meminfo` is unreadable ("[r]efuse the cache
rather than guess", `src/residency/mod.rs:60-62`) **[inspected]**.

---

## 4. The tests

Four, all CPU-only — no device, no CUDA library, no artifact on disk. Three are
new; the fourth is the `:424` test **rewritten**, not deleted.

### 4.1 The count rule and the pinned number

`tests/placement_plan_bytes.rs` (new, `#![cfg(feature = "gguf")]`, so it runs in
the default CPU suite and in `--all-features`) rebuilds the pinned artifact's
335-tensor class table as a real GGUF v3 header and parses it with
`Index::parse_prefix`, then asserts:

| assertion | value |
| --- | --- |
| table size | `335` tensors |
| tensor bytes | `1 595 361 536` |
| `device_weights_bytes(index, true)` | `1 543 234 560` |
| the remainder | `52 126 976` = block 24's Q6_K + every F32 tensor |
| `device_weights_bytes(index, false)` | `0` |

A second test carries the rule rather than the sum: one Q6_K projection in a base
block, one Q6_K tensor in the never-prepared physical block 24, one F32 tensor
beside them and the tied head — the first and the head count, the other two never
do, and the same table on a backend that answers `false` counts `0`.

The fixture caught one real fact about the artifact while being written: physical
block 24 is **not** a gated-delta block. Its `blk.24.*` set is the attention
projections plus the four `nextn` tensors, which is why the artifact's
`attn_k_norm`/`attn_q_norm` count is 7, not 6, and its Q6_K projection count in a
base block is the 335-tensor table's own arithmetic. The fixture now models it
that way, and the first draft's 338-tensor table is what failed before the assert
was trusted.

`0025c`'s caveat stands and is accepted: a literal pinned against the
implementation is weak *unless* the derivation is independent. It is — Sec. 2.3 above
comes from the artifact's own tensor directory, and this test reproduces it from a
table built in the test, so the two cannot drift apart silently.

The scratch arithmetic is pinned in the same file
(`#[cfg(feature = "cuda")]`): `8 941 600` for the head, `223 264` for the widest
projection.

### 4.2 The unknown case

`src/residency/mod.rs::an_undeclared_device_set_prints_a_dash_and_never_a_zero`
asserts `gpu_bytes == None`, the whole line with `gpu_bytes=- gpu_scratch_bytes=-`,
and — the part that makes it a rule rather than a spelling — that
`with_device(0, 0)` prints `gpu_bytes=0 gpu_scratch_bytes=0` and does **not**
contain a dash. Neither state can regress into the other.

### 4.3 The admission pair, both directions

`tests/residency_route.rs`:

- `a_declared_device_set_admits_the_weights_it_places` — a single GPU segment of
  exactly `1 543 234 560` B admits, and `TierLedger::from_plan` carries the same
  budget. This is the placement the old code refused unconditionally.
- `a_device_placement_over_the_declared_set_is_refused_naming_the_tier` — one byte
  more is refused with `BudgetExhausted { tier: Gpu, requested_bytes: 1543234561,
  live_bytes: 0, budget_bytes: 1543234560 }`, and the rendered line is checked to
  name the tier and the real budget.
- `an_undeclared_device_set_admits_no_device_bytes` — the unknown case refuses a
  1-byte GPU placement against budget 0.

The shared `plan()` helper in that file carried `gpu_bytes: 0` **[inspected:
`tests/residency_route.rs:28-37` at `98102789aa6a020f0b871ad42c8e3c6f9e3625fa`]**, so **every** route test ran the
zero-GPU-budget arm. It now declares the pinned set; the two new tests are the
first this file has ever run on a nonzero device budget.

One finding while writing them, worth keeping: the device pair has to declare a
`reject_threshold_bytes` that covers the device set, because the route-total arm
is a **second** refusal that fires on any route larger than the streaming
threshold. The first draft did not, and `admit` refused a correctly-budgeted GPU
route with `budget_bytes: 1048576` — the threshold, not the tier. That is the
existing contract (`src/residency/mod.rs:122-125`, unchanged by this patch) and
the tests now state it instead of colliding with it.

### 4.4 The `:424` test that pinned the defect, rewritten

Before **[inspected, `src/residency/mod.rs:421-431`]**:

```rust
        let plan = TierPlan::for_run(4096, &cache);
        assert_eq!(plan.gpu_bytes, 0);
        ...
            "placement-plan: gpu_bytes=0 ram_cache_budget_bytes=1048576 ..."
```

After: `TierPlan::for_run(1_595_361_536, &cache).with_device(1_543_234_560,
8_941_600)`, the two figures asserted as `Some(...)`, and the whole line asserted
at the honest number. The pin survives — it now pins the truth instead of the
constant. `0025c` placed all three tests in `src/residency/mod.rs`; the patch puts
the two count-rule tests beside the function they pin
(`tests/placement_plan_bytes.rs`) and keeps the plan-level ones where the plan
lives, which is this repository's own split (`tests/residency_route.rs`,
`tests/residency_policy.rs`).

### 4.5 The negative control: what would have caught this

`0025c`'s question, answered with three cheap tests that did not exist:

1. **A test asserting the plan is *known and nonzero* when the product path claims
   device residency.** One line — `assert!(plan.gpu_bytes.unwrap() > 0)` on the
   path whose head is bound resident — fails on `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` by construction. The
   test that existed asserted the opposite, which is why a green suite was
   compatible with a 1.44 GiB lie.
2. **A route test with a nonzero GPU budget.** `admit`'s GPU arm was only ever
   exercised at 0; a single segment on `Tier::Gpu` under a declared budget would
   have shown the structural refusal in one run.
3. **A plan-versus-artifact cross-check.** `artifact_bytes` and `gpu_bytes` are
   printed side by side; a reader can see `gpu_bytes=0` beside
   `artifact_bytes=1595361536` and a run that binds a 417 MB head. `0024` risk 2
   caught it exactly this way, by reading — which is the weakest kind of control
   and the one this fix replaces.

None of the three needs a device or the artifact, so none is blocked by the
hardware HOLD.

---

## 5. W-5 consequence and the exact ordering slot

### 5.1 Why it must land before the single reviewed `--build`

Both bound subject files change: `src/residency/mod.rs` and
`src/local_chat_api/qwen35.rs` are the subjects of **product-efficiency-04**, and
`mod.rs` alone carries the markers of **product-efficiency-04 through -12**
(`src/residency/mod.rs:1`) **[inspected]**; `src/residency/route.rs` and
`tests/residency_route.rs` carry **product-efficiency-06**, `packed_decoder.rs`
**product-core-06/07**, `cuda.rs` **drv-sel-01/02/05/06** and **nvrtc-sel-01..04**.

Measured with `t0028/drift.py` on the ledger as it stood at the cut, base and
patched **[measured]**. Those two rows are the cut's own numbers and they are
**superseded**: they were taken before the ledger was rebuilt at `5eb31e0940f0389bc56a98eac845ecd8a2fc951b`, and
the base they compare against was already drifting, so neither absolute number is
reachable at the landing head. Corrected below (Sec. 5.1.1).

| state | drifted rows | proof failures | new rows |
| --- | --- | --- | --- |
| base `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` (cut; superseded) | **25** | 145 | — |
| base + this patch (cut; superseded) | **34** | 154 | +9 claimed, 18 measured |

The nine rows named here are the part of the count that is still right:
`src/residency/mod.rs` is one file with nine requirement markers on it, so editing
it re-drifts **product-efficiency-04 through -12**. What the cut got wrong is the
exclusion beside it: `product-core-06/07`, `drv-sel-*` and `nvrtc-sel-01..04`
"were already drifted at base and add nothing" was true at `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` only; after
`5eb31e0940f0389bc56a98eac845ecd8a2fc951b` rebuilt the ledger they were clean before the patch and the patch
re-drifts them, so they are new rows and the delta is **18, not 9**.

#### 5.1.1 The measured delta, re-derived at the landing head

Re-derived per commit with the pinned proof gate (`--check`, same ledger, no
`--build` anywhere in the stack) **[measured]**:

| tree | hash-drift | proof failures | drift added here |
| --- | ---: | ---: | ---: |
| landing base `27f354827527ca142745040ea62ea8688a3e2c60` | **3** | **118** | — |
| after the W-3 dialect split | **15** | 130 | +12 |
| after this patch | **32** | **146** | **+17** |

The landing base differs from the review head (`391d8b9694e91c0714e122f722b7d91afe5421e9`, 0/115) by three rows
that the PT-0027 landing re-drifted: `product-accelerator-18`,
`product-core-06` and `product-core-07`. So of the review head's 18 new rows,
`product-core-07` was already drifted at this base and 17 are new here:

```
residency-policy/product-efficiency-04 … -12          9   src/residency/mod.rs
cuda-driver-selection/drv-sel-01, -02, -05, -06        4   src/cuda.rs
nvrtc-generation-selection/nvrtc-sel-01 … -04          4   src/cuda.rs
```

`graph-state/product-core-07` (`src/packed_decoder.rs`) is the eighteenth at the
review head and is already in this base's drift set. The two semantic fixes land
after this patch, inside the same census: they edit `src/residency/mod.rs` and
`tests/placement_plan_bytes.rs`, add no row, and leave the count at 32 / 146.

`0001-window-brief.md:55-70, :275-292` puts W-5 as "one build, one review, one
diff — building earlier means building twice under two reviews", and
`0003-execution-order.md:212-238` restates the plan's own rule: "**a `--build` of
the proof ledger without a completed review of every row it re-stamps is
forbidden**". A gpu_bytes fix landed **after** W-5's `--build` re-opens all
seventeen rows at a tree the build already stamped: the ledger then needs a second
`--build` and a second ledger diff — exactly the double build the brief forbids.
Landed **before**, its seventeen rows are inside the same census and the same
single build.

### 5.2 The slot, per 0003 and 0020

| step | where the next window stands |
| --- | --- |
| 1 | `0020` Sec. 0/Sec. 4: at `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` the alpha.56 window is already an overrun (`count=8 limit=5`); the next commit is the `v0.1.0-alpha.57` recovery commit (`0015b`), tagged in the same push |
| 2 | `0003` Sec. 1 items 2-4: the `0008`+`0009` records, **W-6**, **W-3**; then the `v0.1.0-alpha.58` cut |
| 3 | `0003` Sec. 1 item 6: **W-1**; then the `v0.1.0-alpha.59` cut |
| 4 | `0003` Sec. 1 item 7: **W-4** (the `qwen38_*` rename — it *moves* `packed_decoder.rs` and edits `qwen35.rs`); then the `v0.1.0-alpha.60` cut |
| **5** | **this fix — first counted commit of the window W-5 opens** (was `0003` Sec. 1 item 9's "1st of new window"; W-5 moves to the 2nd) |
| 6 | **W-5**: the census at the reviewed sha, the review record, exactly one `--build`, the ledger diff read back, then the `v0.1.0-alpha.61` cut |

Three constraints on that slot, all measured rather than assumed:

- **After W-4, never before.** W-4 renames the adapter modules and moves
  `src/packed_decoder.rs`; authored before it, this patch's `packed_decoder` hunk
  and its `qwen35.rs` import line are both stale. The regeneration trigger is
  therefore explicit: **any commit that touches `src/packed_decoder.rs`,
  `src/local_chat_api/qwen35.rs`, `src/residency/mod.rs`,
  `src/residency/route.rs`, `src/cuda.rs` or `tests/residency_route.rs` before
  this lands** forces a re-cut (`git apply --check` is the test), re-format,
  re-lint, re-test and re-review.
- **Before W-5's `--build`, never after** (Sec. 5.1).
- **Its own commit, its own review.** It is not candidate 1B: the sprint's
  rollback clause reverts the candidate and keeps the gate
  (`openspec/changes/product-accelerator/sprints/02-accelerated-inference.md:46-47`),
  and a reporting defect reverted with an optimisation takes the honest number
  with it. Separate commits, separate reviews, no PR.

It needs **no device window**: the gate is the four CPU-only tests, the
implementation audit, the proof check and review.

---

## 6. Validation, in a scratch tree with its own `CARGO_TARGET_DIR`

Tree: `t0028/patched`, a copy of `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` with the patch applied (`git apply`
exit 0 in `t0028/apply-base`; the applied tree is byte-identical to the validated
one, `diff -r` clean). The engine checkout was never written.

| check | command | base `98102789aa6a020f0b871ad42c8e3c6f9e3625fa` | patched |
| --- | --- | --- | --- |
| fmt | `cargo fmt --all -- --check` | exit 0 | **exit 0** |
| check | `cargo check --locked --all-targets --all-features` | exit 0 | **exit 0** |
| clippy | `cargo clippy --locked --all-targets --all-features -- -D warnings` | exit 0 | **exit 0** |
| full CPU suite | `cargo test --locked --all-features` | **551 passed, 0 failed** | **558 passed, 0 failed** (+7: the four new tests, one of them a rewritten pin) |
| default-feature suite | `cargo test --locked` | green | **green** (the new integration file is `#![cfg(feature = "gguf")]`, so it is empty without the feature, as the crate's other gguf tests are) |
| implementation audit | `implementation_audit.py --root .` | 330 findings | **the same 330 findings**; discovered tests 568 → 571 |
| citation policy | inside the suite, `tests/citation_policy.rs` | 4/4 | **4/4** (`detector_rejects…`, `provenance_manifest…`, `provenance_and_device…`, `no_abbreviated_sha…`) |
| proof gate | `openspec_proof_gate.py --root . --check` | `hash-drift (25)`, 145 failures (cut; superseded) | `hash-drift (34)`, 154 failures at the cut; **32 / 146 measured at the landing head, +17** (Sec. 5.1.1) |

The audit's finding set is identical — no finding added, none removed; only its
named-test counter moved by the three new tests, which is what a fix that adds
tests must do. The proof gate stays red, as it was: this row adjudicates bytes, it
does not seal anything.

---

## 7. Residual, stated honestly

- **No device took part.** The plan line's agreement with a live device reading is
  `NOT_RUN`: no authorized bare-metal window, no CUDA device, no measurement. This
  record claims the bytes the *index* implies, not an allocation any machine made.
- **No speed, fit or envelope claim.** `1 552 176 160 B` is the artifact's
  implied footprint against H-DD-01's 15.0 GiB yardstick; it is not a fit result
  and not a peak-RSS reading.
- **The predicate's one assumption** (Sec. 2.1) is measured for the pinned artifact
  and would need a second look on any other.
- **`docs/qa/2026-12-29-laptop-endpoint-generation.md:121` is not edited**; it is a
  historical measurement of the old format.
- **The proof ledger is not touched.** Seventeen rows drift at the landing head
  (32 total, from a base of 3) until W-5's reviewed `--build`, by design; the
  cut's own 25 → 34 / +9 count is superseded by Sec. 5.1.1.
- **The patch is not final against a moved head.** Any commit in the six files
  above before it lands means a re-cut and a fresh review (Sec. 5.2).
- **No driver or device gate applies or was run**: this partition touches no
  nvdriver file and no device path, so the mandatory nvdriver source gate is
  outside its scope and the hardware HOLD is untouched. Nothing here is a module,
  installed or loaded, claim.
