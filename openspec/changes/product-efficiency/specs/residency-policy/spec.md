# residency-policy (P4.2, proposed)

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Tier placement is a plan, not a label
<!-- id: product-efficiency-04 -->

The engine SHALL emit an explicit placement plan assigning each tensor or segment to GPU memory, RAM or SSD before allocation, and the plan SHALL report per-tier bytes and a declared fallback and reject threshold.

#### Scenario: Plan fits
- **WHEN** the plan's per-tier bytes fit the resource contract budgets
- **THEN** the engine allocates in plan order and records the plan as that run's placement identity

#### Scenario: Plan cannot fit
- **WHEN** no legal assignment fits the declared budgets
- **THEN** the engine takes the declared visible fallback or rejects before allocating, and never marks the run as fitting

#### Scenario: Tier shares reported
- **WHEN** the plan reports per-tier bytes for the RAM and SSD cache tiers
- **THEN** it reports them against the D-LI-12 shares (90% of host RAM, 50% of the free local NVMe observed at session start) and never counts cached or staged bytes as resident

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-04 | PARTIAL | `src/residency/mod.rs` (`TierPlan`), `src/residency/plan.rs`, `src/residency/reader.rs` | `tests/placement_plan_bytes.rs` `the_pinned_table_implies_the_declared_device_set_without_a_budget`, `a_device_budget_admits_the_widest_tensors_it_holds_and_streams_the_rest`, `the_device_set_is_the_shared_predicate_not_the_tensor_table` and `the_segments_are_the_artifacts_own_bounds_or_the_set_is_refused` (the plan is emitted before allocation with declared bytes) |

### Requirement: Route locality is traceable to counters
<!-- id: product-efficiency-05 -->

The engine SHALL record per route and memory segment the hit and miss counts and bytes read, and SHALL bound read-ahead by a window declared in the plan.

#### Scenario: Warm route
- **WHEN** a repeated route reads segments already resident
- **THEN** the trace shows those hits and the reported locality equals the recorded counters, not an estimate

#### Scenario: Zero-hit route
- **WHEN** a route's recorded hit count is zero across its declared window
- **THEN** the run reports the cold route and applies the declared policy instead of describing the path as cached or fast

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-05 | PARTIAL | `src/residency/mod.rs` (`CacheStats`), `src/residency/stats.rs`, `src/residency/reader.rs` | `tests/residency_cache.rs` `the_line_reports_every_counter`, `second_pass_reports_hits_and_the_first_reports_misses`, `the_plan_declares_each_tier_before_the_first_read` and `tests/cache_attribution.rs` `the_request_row_reports_the_delta_in_a_stable_key_order` |

### Requirement: Cancellation and spill are visible and reversible
<!-- id: product-efficiency-06 -->

The engine SHALL check cancellation at declared segment boundaries, SHALL account spilled and re-read bytes, and SHALL make any budget fallback visible in the result; an unapproved precision, layout or context reduction SHALL NOT substitute for a fallback.

#### Scenario: Cancelled mid-route
- **WHEN** cancellation is requested between segments
- **THEN** the run stops at the next boundary, releases its tier allocations, and reports completed and spilled bytes

#### Scenario: Budget exhausted after admission
- **WHEN** live usage exceeds the plan's budget after admission
- **THEN** the engine spills per the declared policy or rejects with a budget error naming the tier, and does not silently reduce precision or skip tensors

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-06 | PARTIAL | `src/residency/route.rs` (`CancelToken`, `RouteRun::advance`, `ensure_capacity`, `reread`, `FallbackAction`, `identity_preserved`), `src/residency/spill.rs` (`SpillSink`, `SpillStore`, `SpillStats`) | Cancellation at declared segment boundaries with allocation release, spill and re-read byte accounting, post-admission overrun falling back to a declared spill or rejecting with a tier-naming budget error, refusal of precision/layout/context/tensor-set reductions as fallbacks, and two interleaved sessions keeping separate state are covered in `tests/residency_route.rs` (`evidence/pt0013-cancellation-spill.md`); real spill I/O, live request cancellation and serving-loop wiring stay NOT_RUN. |

### Requirement: Row gathers resolve checked rows without promoting whole tables
<!-- id: product-efficiency-07 -->

The engine SHALL resolve every embedding or lookup row gather to a checked `(table identity, row id, row byte range)` tuple, SHALL reject a row id outside the declared row count or addressing padding before any read, and SHALL fetch each row through either a bounded page window or an ingest-verified mapped range. A tall per-layer table SHALL NOT be fetched or promoted whole by default during inference. Record any full promotion explicitly.

#### Scenario: Random versus contiguous rows
- **WHEN** the same row ids are gathered as a contiguous run and in random order
- **THEN** each id resolves to the same checked row range and returns the same bytes; traces show actual fetch counts and coalesced spans for each order, including a tie if both touch the same pages

#### Scenario: Bounded page fetch versus mapped range
- **WHEN** an 88-byte row straddles two pages in a verified mapping or a bounded page window
- **THEN** only the 88 checked bytes are returned; the plan accounts for both pages and any read-ahead, and a window too small for the chosen operation must split the read or reject it

#### Scenario: Tall table stays unpromoted
- **WHEN** a gather touches a small number of rows in the Qwen4 per-layer embedding table (14,080,315,392 B; 88 B per Q5_0 row) or a Flash-Next lookup shard (38,400,184,320 B Q5_1 at 120 B per row, or 32,000,153,600 B Q4_1 at 100 B per row)
- **THEN** only the requested row ranges are returned and physical reads stay within the page and read-ahead budgets without full-table promotion

#### Scenario: Out-of-range row id
- **WHEN** a row id is outside the declared row count or addresses padding or another tensor's range
- **THEN** the gather fails closed before the read and names the table, row id and boundary

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-07 | PARTIAL | `src/residency/gather.rs`, `src/residency/gather_types.rs`, `src/residency/policy.rs` | Checked row resolution, bounded page window vs verified mapping, out-of-range/padding fail-closed, and Qwen4/Flash-Next unpromoted tall-table geometry covered in `tests/residency_gather.rs` and `tests/residency_policy.rs` (`evidence/pt0012-row-gathers.md`); real owned-table execution stays NOT_RUN. |

### Requirement: A virtual mapping is not evidence of residency or I/O
<!-- id: product-efficiency-08 -->

A virtual mapping is not evidence of residency or I/O; the plan SHALL bound the working set and account for actual page and read-ahead traffic separately from rows returned.

#### Scenario: Bounded page fetch versus mapped range
- **WHEN** an 88-byte row straddles two pages in a verified mapping or a bounded page window
- **THEN** only the 88 checked bytes are returned; the plan accounts for both pages and any read-ahead, and a window too small for the chosen operation must split the read or reject it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-08 | PARTIAL | `src/residency/gather.rs`, `src/residency/gather_types.rs` | `GatherMode::VerifiedMapping` requires `ingest_verified`, bounds working-set bytes, and accounts for page and read-ahead traffic separately from rows returned (`tests/residency_gather.rs`, `evidence/pt0012-row-gathers.md`); real mmap/OS page-cache cell stays NOT_RUN. |

### Requirement: Gather rows match an independent reference including repeats and out-of-range
<!-- id: product-efficiency-09 -->

Each row gather SHALL be compared with an independent row reference on pinned ids before graph use, repeated ids SHALL return identical bytes on every occurrence, and an out-of-range id SHALL produce the same typed failure in both paths rather than a substituted row.

#### Scenario: Repeated ids
- **WHEN** a pinned gather contains an id more than once
- **THEN** every occurrence returns identical bytes, the independent reference agrees, and the trace reports distinct rows touched separately from total row requests

#### Scenario: Out-of-range parity
- **WHEN** a pinned id lies outside the reference's declared row count
- **THEN** the engine and the reference return the same typed out-of-range failure, no row bytes are produced and no read occurs

#### Scenario: Reference disagreement or substituted row
- **WHEN** the engine and the independent reference disagree on any row, or a failure substitutes zero, a neighboring row or a whole-table decode
- **THEN** the gather is disabled for that table family and the run stops before graph use

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-09 | PARTIAL | `src/residency/gather.rs` (`reference_read_rows`, `GatherParityGate`) | Byte-exact parity against independent uncached reference, repeated IDs with distinct-row count, out-of-range typed failure parity, and table-family disable on mismatch verified in `tests/residency_gather.rs` (`evidence/pt0012-row-gathers.md`); real owned-pack parity stays NOT_RUN. |

### Requirement: Access traces separate logical from physical amplification
<!-- id: product-efficiency-10 -->

For each route and table the engine SHALL record logical requested bytes, distinct rows or spans touched, physical bytes read, cache or page hits and misses, and the initial cache state. Undefined ratios, including zero denominators or unavailable physical counters, SHALL be marked unavailable, never estimated.

#### Scenario: Cold then warm gather
- **WHEN** the same pinned gather runs cold and then warm
- **THEN** both runs report the same logical bytes and distinct rows, both record actual physical bytes and misses, and equal or worse warm results remain in the report

#### Scenario: Coalescing or cache claim
- **WHEN** a report claims rows were coalesced or cached
- **THEN** the recorded fetch spans and hit counts support that claim; cache state is not inferred from the amplification ratio

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-10 | PARTIAL | `src/residency/gather_types.rs` (`GatherTrace`, `PhysicalCounter`), `src/residency/gather.rs` | Trace separates logical requested bytes, distinct useful bytes, physical bytes read, coalesced spans, hits/misses and initial cache state, returning `None` when physical counters are unavailable (`tests/residency_gather.rs`, `evidence/pt0012-row-gathers.md`); real OS/NVMe cell stays NOT_RUN. |

### Requirement: IO amplification is physical bytes divided by distinct useful bytes
<!-- id: product-efficiency-11 -->

The report SHALL give IO amplification as physical bytes read divided by distinct useful bytes (union of requested ranges in the named observation interval).

#### Scenario: Cold then warm gather
- **WHEN** the same pinned gather runs cold and then warm
- **THEN** both runs report the same logical bytes and distinct rows, both record actual physical bytes and misses, and equal or worse warm results remain in the report

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-11 | PARTIAL | `src/residency/gather_types.rs` (`GatherTrace::io_amplification`), `src/residency/gather.rs` | `tests/residency_gather.rs` `cold_then_warm_amplification_and_unavailable_ratios` computes physical bytes divided by distinct useful bytes over cold and warm runs and keeps an unavailable denominator as None |

### Requirement: Expert banks and row tables use separate placement and coalescing policies
<!-- id: product-efficiency-12 -->

The placement plan SHALL declare one policy for expert-bank reads and a separate policy for row-table gathers, SHALL bound the read-ahead window per bank and the page or coalescing window per table, and SHALL NOT retune either policy as a side effect of the other. Expert accounting SHALL use the per-expert packed sub-tensor as its hit/miss and read-ahead unit.

#### Scenario: Expert bank route
- **WHEN** a routed layer selects 8 of 256 Qwen4 experts, 10 of 512 Flash-Next experts or 6 of 384 DeepSeek experts
- **THEN** record the visited layer, selected expert IDs, packed ranges, hits, misses and actual transfers separately from row gathers; neither total file size nor the routing fraction determines bytes per step

#### Scenario: Independent policy change
- **WHEN** the row-gather page or coalescing window changes, or the expert read-ahead window changes
- **THEN** the other policy's configuration remains unchanged, counters report any shared-cache effects, and a plan that cannot declare the two policies separately is rejected before allocation

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-12 | PARTIAL | `src/residency/policy.rs` (`SplitPlacementPlan`, `SharedPolicyCache`) | Separate `RowTablePolicy` and `ExpertBankPolicy` enforced before allocation, independent window updates, per-expert sub-tensor route traces (Qwen4 8/256, Flash-Next 10/512, DeepSeek 6/384) and shared-cache eviction counters verified in `tests/residency_policy.rs` (`evidence/pt0012-row-gathers.md`); live routed-model traffic stays NOT_RUN. |

### Requirement: Tier plan enforcement
<!-- id: product-efficiency-13 -->
A tier plan SHALL report device bytes as known or unknown, never as a pinned zero. Its admission threshold SHALL equal the sum of the tier budgets the route admits against, and its segments SHALL be bounded by the artifact and sum to it exactly before placement.

#### Scenario: Unknown device bytes are not zero
- **WHEN** the device byte count is not established
- **THEN** the plan reports unknown and no placement treats it as zero bytes

#### Scenario: Threshold follows the admitted budgets
- **WHEN** a route admits a set of tiers
- **THEN** the plan threshold equals the sum of those budgets, and a set above it is refused

#### Scenario: Segments cover the artifact
- **WHEN** segments are assigned before placement
- **THEN** each segment lies within the artifact and the set sums to the artifact size, or the plan is refused

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-13 | PARTIAL | `src/residency/route.rs`, `src/residency/plan.rs` | `tests/residency_route.rs` `overrun_without_declared_policy_rejects_naming_the_tier`, `post_admission_overrun_spills_and_counts_transfer_bytes`, `overrun_past_spill_ceiling_rejects_with_spill_unavailable`, `spill_tier_equal_to_home_tier_rejects_instead_of_spilling` and `a_device_placement_over_the_declared_set_is_refused_naming_the_tier` |

### Requirement: RAM and SSD tiers serve the resident path with measured locality
<!-- id: product-efficiency-14 -->
The engine SHALL maintain a bounded RAM tier in front of an optional file-backed SSD tier, SHALL demote evicted ranges to SSD and promote them on re-read, and SHALL report per-tier bytes and events so a served run's locality is measured. The tiers SHALL preserve bytes exactly and SHALL NOT change model arithmetic or silently substitute a different placement.

#### Scenario: Demotion and promotion preserve bytes
- **WHEN** a RAM eviction writes a range to the SSD tier and a later read requests it
- **THEN** the same bytes return from SSD, the promotion is counted, and the artifact is not read again

#### Scenario: Tier counters reconcile
- **WHEN** a run completes with both tiers active
- **THEN** RAM hits and misses, demoted ranges and bytes, SSD hits and promoted ranges and bytes reconcile with the tier's own transfer counters

#### Scenario: The served path uses the tiers
- **WHEN** the CUDA listener prepares and serves with an SSD tier configured
- **THEN** preparation and per-token reads pass through the tiered source and report per-tier counters without whole-table promotion

#### Scenario: A lower-tier failure fails closed
- **WHEN** the SSD path is unwritable or its ceiling is reached
- **THEN** the range stays resident and the read fails with a named error, rather than dropping bytes or changing output

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-14 | PARTIAL | `src/residency/cache.rs`, `src/residency/plan.rs`, `src/residency/ssd.rs`, `src/residency/stats.rs` | `tests/tiered_prepare.rs` `preparation_reads_through_the_tiers_and_preserves_logits` and `tests/residency_cache.rs` `an_evicted_range_demotes_to_ssd_and_promotes_with_identical_bytes`, `a_full_ssd_tier_keeps_the_range_resident_and_fails_closed`, `the_spill_file_stays_within_its_ceiling_and_counters_reconcile` |

### Requirement: Per-tensor placement feeds the RAM and SSD tiers
<!-- id: product-efficiency-15 -->
The loader SHALL place each tensor by a declared per-tensor placement set derived from a device budget, SHALL stream every other tensor through the tiered RAM/SSD source, and SHALL preserve the exact output rows of the all-device path. Placement SHALL NOT change arithmetic or silently substitute a precision or layout.

#### Scenario: Placement follows the declared budget
- **WHEN** a load runs with a declared device budget and a per-tensor placement set
- **THEN** every tensor in the set is placed on the device, every other tensor is served by the tiered source, and the plan reports the admitted device set

#### Scenario: Streamed tensors keep exact rows
- **WHEN** the same load runs with the full placement set and with the reduced one
- **THEN** both runs return identical output rows, and no precision or layout is substituted for a streamed tensor

#### Scenario: Tier counters attribute the streamed traffic
- **WHEN** a run streams tensors outside the device set
- **THEN** those reads appear in the RAM and SSD tier counters, with no whole-table promotion and no unaccounted device bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-15 | PARTIAL | `src/residency/placement.rs`, `src/qwen35_head.rs` | `tests/placement_streaming.rs` `the_smallest_retainable_tensors_stream_with_bit_identical_rows`, `streamed_rows_equal_the_all_device_path_exactly`, `streamed_reads_are_counted_and_the_plan_reports_the_admitted_set` and `tests/placement_streaming_guards.rs` `a_budget_overrun_and_an_unplaced_tensor_are_refused_by_name` |

### Requirement: Every served model reads through the tiered cache
<!-- id: product-efficiency-16 -->
Every served model SHALL read artifact bytes through the shared tiered cache, and one request SHALL report the RAM and SSD bytes it served and fetched beside the cumulative counters.

#### Scenario: The Qwen3.6 adapter's reads are counted in the same cache
- **WHEN** the Qwen3.6 adapter serves a request with the tier configured
- **THEN** its artifact reads appear in the same RAM and SSD counters the Qwen3.8 path reports, and no served model keeps a private uncounted read path

#### Scenario: Per-request attribution reports RAM/SSD delta separately from cumulative
- **WHEN** a request completes against the shared cache
- **THEN** the report gives that request's RAM and SSD bytes served and fetched as a delta, beside the unchanged cumulative counters

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-16 | PARTIAL | `src/local_chat_api/device.rs`, `src/local_chat_api/qwen36.rs`, `src/minicpm5_graph.rs`, `src/qwen36_generate.rs` | `tests/qwen36_tiered_reads.rs` `every_adapter_source_reads_one_shared_counter_set`, `the_adapter_seam_feeds_the_ssd_tier_and_reports_its_counters`, `the_minicpm5_session_seam_reads_through_the_same_cache` and `tests/device_selection.rs` `a_run_without_a_device_index_reaches_the_artifact_gate` |

### Requirement: Cache attribution and read-ahead stay measured and bounded
<!-- id: product-efficiency-17 -->
Each request SHALL report its own RAM/SSD cache delta, and the read-ahead window SHALL stay a bounded fill with no whole-table promotion.

#### Scenario: Per-request delta reports hits, misses, SSD hits, promotions, demotions and artifact bytes
- **WHEN** a request completes
- **THEN** its delta reports RAM hits and misses, SSD hits, promoted and demoted ranges and the artifact bytes read, and the delta reconciles with the cumulative counters

#### Scenario: A fill stays within the declared window and no table is promoted whole
- **WHEN** a read triggers a read-ahead fill
- **THEN** the filled range stays inside the declared window, no table is promoted whole, and a wider fill request is refused rather than silently widened

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-efficiency-17 | PARTIAL | `src/residency/cache.rs`, `src/residency/stats.rs`, `src/local_chat_api/served.rs` | `tests/cache_attribution.rs` `the_request_row_reports_the_delta_in_a_stable_key_order`, `repeated_reads_inside_a_window_never_inflate_bytes_read`, `a_read_wider_than_the_window_is_served_uncached_not_widened`; `tests/residency_cache.rs` `the_reported_window_never_exceeds_the_budget`; `tests/served_cache_env.rs` `the_served_cache_reads_the_declared_pair_from_the_process_environment`; `tests/reqid_join.rs` `the_pair_carries_the_delta_and_the_declared_counter_set` |
