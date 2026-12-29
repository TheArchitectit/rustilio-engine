# PT-0011: bounded RAM read tier and route counters (SL-0014, TK-0045 through TK-0049)

Implementation revision: the commit that carries this record. This is synthetic
and library test evidence from the laptop, not independent acceptance, a
throughput result, a quality result or device qualification.

## What the change is

The file-backed Qwen3.8 path streams every weight tile from the artifact on each
matvec. Between the artifact and the projections this record places one bounded
RAM tier and the counters requirement product-efficiency-05 asks for.

- `src/residency/mod.rs` holds a byte-range cache keyed by start offset. A read
  that falls inside a retained range is served from RAM. A miss fills the
  request plus read-ahead up to the declared window, capped at the budget: the
  window is the read-ahead floor, the budget the ceiling, and nothing fills past
  the budget. A single read larger than the budget bypasses the cache instead of
  displacing it.
- The budget follows D-LI-12: 90% of the host RAM read from `/proc/meminfo`,
  clamped below the H-DD-01 host-RSS ceiling less a 2 GiB headroom. A host with
  no readable memory figure gets no cache rather than a guess. The window and
  the budget each have an environment override so a cell can pin them.
- Eviction is least-recently-used and occupancy is exact: a fill replaces the
  ranges it overlaps, so `used_bytes` is the retained bytes, not a sum of fills.
- `TierPlan::line` is the product-efficiency-04 plan. The server builds it from
  the parsed header index and prints it before the CUDA backend is created and
  before the model is prepared, so the plan is on the log ahead of the first
  weight read. It reports GPU bytes, the RAM cache budget, the SSD backing bytes
  (zero: nothing spills to the SSD tier yet), the artifact weight bytes, the
  read-ahead window and the declared reject threshold. The threshold is declared,
  not enforced, and it is an artifact-size figure: no code compares the artifact
  against it, the cache reports no bypass counter, and an oversized artifact's
  ordinary-sized reads still fill and evict. The record names the point at which
  the RAM tier no longer holds the artifact; nothing acts on it yet.
- `FileBackedQwen35` shares one cache across sessions and reports the counters
  after each request: hits, misses, hit and miss bytes, bytes physically read
  from the artifact (including the read-ahead tail, so a window fill is never
  reported as a logical request length), fills, evictions, occupancy, budget and
  window.

## Budget policy

| Host RAM | Cache budget | Binding term |
| --- | --- | --- |
| 15 GiB (the laptop cell) | 14,495,514,624 B (13.5 GiB) | the 90% share |
| 64 GiB (the ratified envelope) | 53,687,091,200 B (50 GiB) | the H-DD-01 headroom |
| unreadable | 0 | refusal, not a guess |

## Tests

`residency::tests` (twelve tests, all pass at the submitted head):

| Test | Observation |
| --- | --- |
| `second_pass_reports_hits_and_the_first_reports_misses` | Counters report one hit and one miss with the exact byte counts. |
| `a_read_inside_a_filled_window_hits_without_a_second_fill` | A read inside the read-ahead window is a hit; a second fill is not emitted. |
| `a_miss_fills_only_the_declared_window` | Retained bytes equal the window, not the request. |
| `a_request_larger_than_the_budget_bypasses_and_retains_nothing` | A request above the budget reads directly and retains nothing. |
| `the_oldest_range_is_evicted_before_the_budget_is_exceeded` | Occupancy stays at the budget and the evicted range misses next time. |
| `a_zero_budget_caches_nothing_and_still_reads` | A zero budget is a working pass-through, not an error. |
| `reads_clamp_at_the_end_of_the_source` | Reads clamp at end of file. |
| `the_budget_is_the_share_of_ram_clamped_below_the_rss_ceiling` | The 15 GiB and 64 GiB rows of the policy table above. |
| `the_plan_declares_each_tier_before_the_first_read` | The plan line reports every tier, the artifact bytes, the zero SSD backing and the declared reject threshold. |
| `the_line_reports_every_counter` | The stats line carries every counter key, including the physical bytes read. |
| `the_reported_window_never_exceeds_the_budget` | A window above the budget is reported as the budget, the effective read-ahead bound. |
| `a_request_exactly_the_budget_flushes_the_cache_and_fills` | A request equal to the budget evicts the retained range and occupies the budget. |

Reproduce: `cargo test --locked --all-features residency` under the repository
source and toolchain policy. The all-features suite passes at the submitted
head on the laptop.

## What this does not show

- `NOT_RUN`: any effect on the endpoint's per-token time. The counters exist; no
  measured run with the cache warm has been recorded, so the 17.392 to 78.173
  seconds per completion token baseline stands unchanged. Next rung.
- `NOT_RUN`: per-route and per-segment attribution. The counters are
  process-cumulative and labelled `scope=cumulative`; task 4.2a.8's per-route
  ratios stay open.
- `NOT_RUN`: the SSD tier beyond declaring the backing bytes. The 50% share is
  recorded in D-LI-12 and the resource contract; the plan reports zero until
  the tier exists, and nothing observes free local NVMe yet.
- `NOT_RUN`: the per-tier byte ledger of task 4.2a.3. The plan carries four
  aggregates and a threshold, not the per-tensor and per-segment assignment
  product-efficiency-04 describes, and it does not reconcile with the
  resource-contract terms (KV, activations, scratch).
- `NOT_RUN`: the Qwen4 lead cell of task 4.2a.2. Only the small calibration cell
  is wired to the cache.
- `NOT_RUN`: the row-gather policy, the expert/row-table split and the
  Flash-Next and DeepSeek reject cases (4.2a.5 through 4.2a.10), which do not
  own the Qwen4 cell above.
- `NOT_RUN`: enforcement of the declared reject threshold. It is reported in the
  plan line; no request is refused and no fallback path is executed until 4.2b.
- The budget is a runtime figure, not a measurement of what the engine actually
  needs.

## Review round 1 and the corrections

An independent reviewer returned REJECT at
`2e470889c00540c6c823a0d87aaf9bf4967c7d4f` with four findings, all accepted:

| Finding | Correction |
| --- | --- |
| R-01 the plan line was emitted after backend allocation and the first weight read | The server builds the plan from the parsed header index and prints it before `Cuda::new` and before `prepare`; `prepare` no longer owns the cache choice, it takes the cache the server made. The accessor that recomputed a late plan is removed so nothing can drift from the emitted one. |
| R-02 no declared fallback/reject threshold (product-efficiency-04) | `TierPlan` carries `reject_threshold_bytes` (the RAM budget plus the declared SSD backing) and the plan line reports it. Declared, not enforced: see the `NOT_RUN` item above. |
| R-03 `ssd_backing_bytes` restated the weight total | `ssd_backing_bytes` reports 0, since nothing spills to the SSD tier yet, and the weight total has its own `artifact_bytes` key. |
| R-04 no counter for bytes physically read | `CacheStats.bytes_read` counts every byte fetched from the artifact, bypass reads included, so a window fill is never reported as the logical request length. |

After the corrections: `cargo fmt --check` clean, `cargo test --locked
--all-features` passes (10 residency tests), `clippy --all-targets -D warnings`
clean and the release build succeeds, all on the laptop. The corrected commit is
the one that carries this record.

## Review round 2 and the corrections

The re-review at `ad64042b0da30fdc27c4b87863f49bc82b832481` verified R-01
through R-04 and R-06 fixed and returned REJECT (narrow) on the record, not the
cache code. All accepted:

| Finding | Correction |
| --- | --- |
| N-01 R-05 carried: no per-tensor ledger, and the Qwen4 lead-cell half of 4.2a.2 was misattributed | Two explicit `NOT_RUN` rows now name 4.2a.3's ledger reconciliation and 4.2a.2's Qwen4 lead cell; the misattribution is removed. |
| N-02 the threshold doc said the artifact "is refused" | The doc comment says it would be refused and is not enforced until 4.2b. |
| N-03 the SSD share was said to be "recorded and reported" | It is recorded in D-LI-12 and the resource contract; the plan reports zero. |
| N-04 the counters were unlabelled and the record called them per request | The line carries `scope=cumulative`, and the record says process-cumulative. |
| N-05 plan and counters used different streams | Both print on the same stream. |
| N-06 an impossible offset conversion served offset 0 | It returns an error instead. |
| N-07 the reported window was the configured one | It reports the effective window, `min(window, budget)`, and the budget-equal flush has its own test. |

After the round-2 corrections: `cargo fmt --check` clean, `cargo test --locked
--all-features` passes (12 residency tests), `clippy --all-targets -D warnings`
clean and the release build succeeds, all on the laptop at the commit that
carries this record.
