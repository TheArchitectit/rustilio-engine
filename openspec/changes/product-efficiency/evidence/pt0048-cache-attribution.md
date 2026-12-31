# PT-0048 evidence: per-request cache attribution and a bounded read-ahead

Recorded 2026-12-31 on the CPU-only test path. This record supports
`product-efficiency:product-efficiency-17` (tasks 12.1–12.3). It is a counter
and bound result from the unit suite; it makes no device, driver, model-quality,
real-NVMe or P5 claim.

Recorded at the reviewed code revision
`41f9480c8c2e54fb2dcdb1d1fd1f1cc95d015566` ("Report one request's cache delta
and bound the read-ahead fill"). The review fixups that followed it are
comment, format and test only: they extend `// spec:` bindings, append the four
SSD physical counters to the request row (keys appended in the cumulative
order, before `window_bytes`, pinned by the same exact-string test), add one
gate test, and edit this record. No counter is recomputed, no bound moves and
no existing row key is renamed, reordered or removed.

## Design (task 12.1)

The cumulative row keeps every key it had. Its only addition, appended last, is
the measured read-ahead:

```
residency: scope=cumulative hits= misses= hit_bytes= miss_bytes= bytes_read= fills= evictions= used_bytes= budget_bytes= window_bytes= ssd_hits= ssd_hit_bytes= demoted_ranges= demoted_bytes= promoted_ranges= promoted_bytes= ssd_used_bytes= discarded_ranges= discarded_bytes= ssd_spilled_bytes= ssd_reread_bytes= ssd_spill_events= ssd_reread_events= read_ahead_bytes=
```

The second row is one request's own delta, in the cumulative row's key order
over the subtractable counters, with the declared bound and the measured tail
last. The exact format is pinned by
`tests/cache_attribution.rs::the_request_row_reports_the_delta_in_a_stable_key_order`:

```
residency-request: scope=request req=<join-key> hits= misses= hit_bytes= miss_bytes= bytes_read= fills= evictions= ssd_hits= ssd_hit_bytes= demoted_ranges= demoted_bytes= promoted_ranges= promoted_bytes= discarded_ranges= discarded_bytes= ssd_spilled_bytes= ssd_reread_bytes= ssd_spill_events= ssd_reread_events= window_bytes= read_ahead_bytes=
```

- Every counter `since` differences is carried, the four SSD physical counters
  `ssd_spilled_bytes`, `ssd_reread_bytes`, `ssd_spill_events` and
  `ssd_reread_events` included; they sit in the cumulative row's order, ahead of
  the two trailing keys.
- The gauges `used_bytes` and `ssd_used_bytes` are deliberately absent: they are
  occupancy at the snapshot, so their difference is not a transfer and would
  read as one. `window_bytes` is the declared bound the request's fills stayed
  inside, and it is not a delta either.
- `CacheStats::since(&before)` supplies the figures. It carries
  `read_ahead_bytes` as a delta like every other counter [inspected].
- Cross-model seam, exact signature (src/local_chat_api/served.rs):

  ```rust
  pub fn report_request_cache(stats: &CacheStats, req: &str)
  ```

  It prints `stats.request_line(req)` and is gated by `served_recording()`
  (`RUSTILIO_PROFILE=1`) and by nothing else, so a fully warm request prints a
  row of hits rather than silence. An adapter that cannot see the server request
  id passes `-`; the Qwen3.8 path does exactly that today.

  The gate is asserted, not only inspected: the switch is the pure predicate
  `recording_enabled(Option<&OsStr>)` and the row is `request_cache_row(...,
  recording)`, so `the_request_cache_row_prints_only_when_recording_is_on`
  drives both positions without touching the environment — the row exists when
  recording is on (`Some`), is absent when it is off (`None`), and only `"1"`
  turns it on.
- The Qwen3.8 adapter calls it once per request, beside the cumulative row, in
  `report_residency` (`src/local_chat_api/qwen35.rs:116-129`); `served_facts`
  keeps the three existing scalar keys `file_bytes`, `cache_hits` and
  `cache_misses` with their prior semantics (`file_bytes = delta.bytes_read`)
  and no field was removed or renamed [inspected].
- The Qwen3.8 backend does not observe the request id; the served row's `req` is
  the join key and is printed by `served::emit`. The inference loop holds one
  request at a time, so a request row and its `PROFILE` row are adjacent. This
  is the one attribution gap left, and the lead can close it in one line; see
  the last section.

## Design (task 12.2)

- The fill is the declared window capped by the budget and is never widened to
  the request: `RangeCache::fill_len` (`src/residency/cache.rs:158-162`, one
  named site, used at `:193` and `:200`). A read wider than that fill is served
  uncached through the existing bypass shape (`src/residency/cache.rs:189-198`)
  and counted as a miss (`misses`, `miss_bytes`, `bytes_read`, no `fills`, no
  retention) [inspected]. This replaces the earlier
  `len.max(window).min(budget)` widening, which is why
  `tests/residency_cache.rs::a_request_exactly_the_budget_flushes_the_cache_and_fills`
  is now `a_request_wider_than_the_window_bypasses_and_leaves_the_fill_alone`;
  that is a deliberate contract change, recorded here, not a test weakened to
  pass.
- `read_ahead_bytes` increments by `filled - len` in the fill path only
  (`src/residency/cache.rs:241-244`). A promotion from SSD and a bypassed read
  add nothing, because neither fetches a tail [inspected].
- The gather bound is unchanged and reused rather than re-implemented:
  `RowGatherer::check_no_whole_promotion` still refuses a table wider than the
  working set, and every coalesced span is still clamped to the window budget.

## Measured (task 12.2, 12.3)

`cargo test --locked` on the CPU-only path: 375 passed, 0 failed, 1 ignored.
`cargo test --locked --all-features`: 635 passed, 0 failed, 138 ignored.
`cargo fmt --all -- --check`: PASS.
`cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
No GPU, CUDA library or downloaded model was used [measured].

The counts above are measured at the fixup revision, after the review's fixes;
at the reviewed revision `41f9480…` they were 375 / 634 / 138. The difference is
the one added gate test, which lives in `src/local_chat_api/served.rs` and so
counts in the `--all-features` suite only, beside the default suite's unchanged
375 [measured].

`tests/cache_attribution.rs` (new, 6 tests) plus two in-file tests in
`src/local_chat_api/served.rs` — one that pins the helper's row, one that pins
its gate:

- `one_request_delta_reconciles_with_the_cumulative_counters` — a request of
  three reads against a 32-byte RAM budget and a 16-byte window with an SSD tier
  attached reports `misses=3 hits=0 ssd_hits=1 ssd_hit_bytes=16
  promoted_ranges=1 promoted_bytes=16 demoted_ranges=2 demoted_bytes=32
  bytes_read=32 read_ahead_bytes=0`, and every counter satisfies
  `after = before + delta`. The counting source handed over exactly 48 bytes for
  the two artifact fills, so `bytes_read` agrees with the artifact and not with
  itself. A promotion reads no artifact byte.
- `a_miss_fills_the_declared_window_and_counts_the_tail` — a 1 KiB read on a
  4 KiB window reads 4096 bytes and reports `read_ahead_bytes=3072`; the
  counting source agrees byte for byte.
- `repeated_reads_inside_a_window_never_inflate_bytes_read` — six further reads
  inside the filled 8 KiB window add `hits=6 hit_bytes=6144`, leave
  `fills=1`, `bytes_read=8192` and `read_ahead_bytes=7168` unchanged, and the
  request delta for that span is `bytes_read=0 read_ahead_bytes=0`.
- `a_read_wider_than_the_window_is_served_uncached_not_widened` — a 4 KiB read
  on a 1 KiB window misses, reads its own 4096 bytes, fills nothing, retains
  nothing and reports `read_ahead_bytes=0`; a later 1 KiB read inside the window
  is still cached.
- `no_sequence_of_reads_promotes_the_table_whole` — 256 sequential 1 KiB reads
  over a 256 KiB artifact with an 8 KiB budget and a 4 KiB window read each byte
  once (`bytes_read=262144`), peak occupancy equals the budget and never passes
  it, `fills=64`, `hits=192`, `evictions>0`, and peak occupancy is strictly
  below the table size, so the table was never resident whole.

`tests/residency_gather.rs` (additive,
`the_read_ahead_fill_stays_inside_the_window_and_promotes_no_table_whole`):
gathering all 4096 rows of a 352 KiB table with a 16 KiB window and a 1 MiB
declared read-ahead keeps resident bytes inside the window, keeps every
coalesced span inside the window, records `whole_table_promoted=false`, and
matches the counting source's byte count. `check_no_whole_promotion` refuses the
table before any read. Negative result kept: `read_ahead_bytes_fetched` is 0 for
this gather, because contiguous pages coalesce across the whole window and the
tail has nothing left to widen — the requested span already filled the bound.

`tests/residency_cache.rs` (pinned strings keep working): the cumulative row's
exact-string test gained the appended `read_ahead_bytes=24` key and no other
change.

## Gaps and NOT_RUN

| Row | State | Blocker | Owner |
| --- | --- | --- | --- |
| Served attribution on the live lane with the pinned Q6_K pack | NOT_RUN | needs a device window and the pinned 1,606,323,584-byte artifact | lead schedules the window |
| Real-NVMe SSD attribution | NOT_RUN | the SSD tier is exercised on a temporary local file in tests only; no storage-layer measurement is taken | lead names the storage cell |
| Per-request `req` join key on the residency row | OPEN | the Qwen3.8 backend does not observe the server request id | one-line patch below |

- No whole-table promotion is proven for the served table at run time; it is
  proven for the bounded cache and for the gatherer. The served figure is
  therefore a bound, not a measurement of the pinned table.
- The read-ahead is a locality counter. It says how many bytes a fill fetched
  past the request; it says nothing about latency.
- No device, driver, P5 or model-quality claim is made.

## One-line patch for the lead (outside this partition's files)

`src/local_chat_api.rs:829` — `report_served` holds the join key as `id` and the
facts as `facts`. Once `ServedFacts` carries the request delta (an additive
field), the row joins with the request id by printing the helper there instead of
passing `-` in the adapter:

```
served::report_request_cache(&delta, id);
```

The sibling adapters' call is the same helper, with their own delta [inspected].
`scripts/measure-served-qwen35.py` reads only lines starting with `PROFILE `
(`:189`), so the new row needs no harness change and no checksum regeneration
[inspected].
