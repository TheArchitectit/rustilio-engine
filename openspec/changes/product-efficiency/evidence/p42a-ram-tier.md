# PT-0011: bounded RAM read tier and route counters (SL-0014, TK-0045 through TK-0049)

Implementation revision: the commit that carries this record. This is synthetic
and library test evidence from the laptop, not independent acceptance, a
throughput result, a quality result or device qualification.

## What the change is

The file-backed Qwen3.8 path streams every weight tile from the artifact on each
matvec. Between the artifact and the projections this record places one bounded
RAM tier and the counters requirement product-efficiency-05 asks for.

- `src/residency.rs` holds a byte-range cache keyed by start offset. A read that
  falls inside a retained range is served from RAM; a miss fills at most the
  declared read-ahead window, never the whole tensor, and a request larger than
  the budget bypasses the cache instead of displacing it.
- The budget follows D-LI-12: 90% of the host RAM read from `/proc/meminfo`,
  clamped below the H-DD-01 host-RSS ceiling less a 2 GiB headroom. A host with
  no readable memory figure gets no cache rather than a guess. The window and
  the budget each have an environment override so a cell can pin them.
- Eviction is least-recently-used and occupancy is exact: a fill replaces the
  ranges it overlaps, so `used_bytes` is the retained bytes, not a sum of fills.
- `TierPlan::line` is the product-efficiency-04 plan: it reports GPU bytes, the
  RAM cache budget, the SSD backing bytes and the weight bytes before the first
  read, and the local chat server prints it at startup.
- `FileBackedQwen35` shares one cache across sessions and reports the counters
  after each request: hits, misses, hit and miss bytes, fills, evictions,
  occupancy, budget and window.

## Budget policy

| Host RAM | Cache budget | Binding term |
| --- | --- | --- |
| 15 GiB (the laptop cell) | 14,495,514,624 B (13.5 GiB) | the 90% share |
| 64 GiB (the ratified envelope) | 53,687,091,200 B (50 GiB) | the H-DD-01 headroom |
| unreadable | 0 | refusal, not a guess |

## Tests

`residency::tests` (nine tests, all pass at the submitted head):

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
| `the_plan_declares_each_tier_before_the_first_read` | The plan line reports every tier and the weight bytes. |

Reproduce: `cargo test --locked --all-features residency` under the repository
source and toolchain policy. The all-features suite passes at the submitted
head on the laptop.

## What this does not show

- `NOT_RUN`: any effect on the endpoint's per-token time. The counters exist; no
  measured run with the cache warm has been recorded, so the 17.392 to 78.173
  seconds per completion token baseline stands unchanged. Next rung.
- `NOT_RUN`: per-route and per-segment attribution. The counters are per request,
  cumulative for the process; task 4.2a.8's per-route ratios stay open.
- `NOT_RUN`: the SSD tier beyond declaring the backing bytes. The 50% share of
  D-LI-12 is recorded and reported; nothing spills to it yet.
- `NOT_RUN`: the row-gather policy, the expert/row-table split, the Qwen4 lead
  cell and the Flash-Next and DeepSeek reject cases (4.2a.5 through 4.2a.10).
- The budget is a runtime figure, not a measurement of what the engine actually
  needs; a plan that cannot fit still has no visible fallback path until 4.2b.
