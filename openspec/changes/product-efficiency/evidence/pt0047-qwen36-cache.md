# PT-0047 evidence: every served model reads through the tiered cache

Recorded 2026-12-31. This record supports
`product-efficiency:product-efficiency-16`. It is a source and CPU-suite
result on synthetic sources, not a device result, not a real-pack cache
measurement on the 35B artifact and not a P5 qualification.

## Design (task 11.1)

- `src/qwen36_generate.rs` now holds `cache: Rc<RefCell<RangeCache>>` on
  `FileBackedQwen36`, and one public source opener,
  `qwen36_generate::cached_source(open, &cache)`, is the adapter's **only**
  construction site for artifact reads. `prepare` opens preparation through it,
  so the head and decoder weight reads before the first token are counted in
  the same tier the sessions use; `start_session` opens every session source
  through it too. The session field is `source: CachedReader<R>`.
  `residency_stats()` on the adapter and on the session both return the shared
  `CacheStats`; callers take a per-request delta with `CacheStats::since`.
- `prepare` keeps the cache-free signature the loopback listener already
  called, so no existing caller breaks; it builds
  `RangeCache::from_env()` internally. `prepare_with_cache` takes a caller-owned
  handle, so two adapters can report one counter set. No settings field was
  added: the existing `RUSTILIO_CACHE_RAM_BYTES` and
  `RUSTILIO_CACHE_WINDOW_BYTES` env overrides size the tier, and
  `RangeCache::attach_ssd` remains the only SSD entry point.
- `src/minicpm5_graph.rs` does the same for the served MiniCPM5 graph:
  `cache` on `PreparedMiniCpm5`, `minicpm5_graph::cached_source` for every
  session source (replacing `std::fs::File::open(&self.artifact)`),
  `prepare_with_cache` beside the unchanged `prepare`, and
  `residency_stats()`.
- `src/local_chat_api.rs` (two regions only): the MiniCPM5 and Qwen3.6 loopback
  answer paths now fill `ServedFacts.file_bytes`, `cache_hits` and
  `cache_misses` from `residency_stats().since(&before)` and nothing else.
  Existing fields only; no field was added, removed or renamed. The facts
  helper itself lives in `src/local_chat_api/served.rs`
  (`served::request_facts(now, before, req)`), so the listener file did not
  grow. That helper prints two cache rows per request — the request's own delta
  as `residency-request: scope=request req=…` and the post-request process
  snapshot as `CacheStats::line()`, `residency: scope=cumulative …` — so the
  delta appears beside the totals instead of being labeled as them.
  `src/local_chat_api/minicpm5.rs` threads the cache into the CPU listener and
  counts preparation through the same handle.
- The pinned MiniCPM5 identity — `PACK_BYTES`, `PACK_SHA256`,
  `REPOSITORY_COMMIT`, `Identity`, `Identity::measure`, `require_pinned` and
  `verify_identity` — moved unchanged into the new `src/minicpm5_identity.rs`
  (77 lines, still `// spec: minicpm5-packed-moe-03`, the binding the moved code
  carried in `src/minicpm5_graph.rs`) because the graph module was
  already over its ceiling. `minicpm5_graph` re-exports every moved name, so
  `minicpm5_graph::Identity`, `minicpm5_graph::PACK_BYTES` and
  `minicpm5_graph::verify_identity` keep working for the tests and the
  listener. It is a move, not a rewrite: the pin and the refusal are the same
  bytes. `src/minicpm5_graph.rs` line 1 now reads
  `// spec: minicpm5-packed-moe-03, product-efficiency-16`, because that module
  also holds the cache field, the cached source opener and the second
  constructor.
- `tests/gguf.rs`'s synthetic Qwen3.6 rows pass `RangeCache::new(0, 1)`: a zero
  budget stores nothing, so no read-ahead can reach past the tile a row asked
  for and the fault-injection row still counts exactly one denied final head
  tile. Zero budget keeps its meaning — it bypasses storage and still counts
  every read.
- What "shared" means here, stated precisely: both adapters read through the
  same `CachedReader`/`RangeCache` type and the same counter set **instance**
  when a caller hands both the same `Rc`, which is what the seam row asserts.
  Each listener still builds its own handle today (the Qwen3.8 listener in
  `src/local_chat_api/qwen35.rs`, the Qwen3.6 one inside `prepare`), so two
  listeners in one process report two counter sets over one cache policy, not
  one set across both. Sharing one instance across listeners is a caller
  change, not an adapter change, and it is not claimed as measured.

## Counter coverage (task 11.2, measured)

`tests/qwen36_tiered_reads.rs`, 8 tests, all passing in the all-features
suite. Sources are local synthetic `Cursor`s that also count the bytes they
physically serve, so the cache counter and the artifact agree:

| Row | Observed |
| --- | --- |
| first pass, 16 x 4096 B through `cached_source`, 1 MiB budget | `misses=16`, `hits=0`, `miss_bytes=65536`, `bytes_read=65536`, equal to the source's own served bytes |
| second pass, same cache, new cursor | `hits=16`, `hit_bytes=65536`, `bytes_read` unchanged, source served 0 bytes; `since(before)` reports `hits=16`, `misses=0`, `bytes_read=0` |
| preparation cursor and session cursor on one handle | one counter set: `misses=1`, `hits=1`, `bytes_read=4096` |
| Qwen3.8 construction site (`CachedReader::new`) and the Qwen3.6 seam on one handle | `hits+misses=2`, `bytes_read=4096` — one set, both adapters |
| 8 KiB RAM budget, 4096 B window, 1 MiB SSD ceiling, two passes | `ssd_hits=16`, `ssd_hit_bytes=65536`, `promoted_bytes=65536`, `demoted_ranges` and `ssd_used_bytes` reconcile; the second pass served 0 artifact bytes while still counting 16 SSD hits |
| zero-budget cache | stores nothing, still reports `misses=1`, `bytes_read=4096` |
| MiniCPM5 session seam | first cursor misses and counts the bytes, second cursor hits |

The SSD reconciliation row is the one that proves the tier, not just the RAM
cache, is on the adapter's path. The independent assertion there is
`delta.bytes_read == served`, the cache's own byte counter against the
counting source's physically served bytes; the neighbouring
`bytes_read + ssd_hit_bytes + hit_bytes` identity is counter bookkeeping that
holds because every request length equals the window in that test, so it is
recorded as bookkeeping and not as proof. The earlier version of the assertion
compared `bytes_read` with `hit_bytes + miss_bytes` and failed
(`bytes_read=65536` against `131072`): a miss served by the SSD tier is still a
miss, and its bytes are counted in `ssd_hit_bytes`, not in `bytes_read`. The
corrected assertion records that semantics as a negative result kept in the
test.

## Correctness (measured)

- `cargo fmt --all -- --check`: PASS.
- `cargo test --locked`: 368 passed, 0 failed, 1 ignored, 108 suites (unchanged:
  `local_chat_api` is behind the `local-chat-api` feature, so the new rows run
  in the all-features suite).
- `cargo test --locked --all-features`: 637 passed, 0 failed, 138 ignored, 108
  suites (626 before this partition, plus the 8 tiered-read rows and the 3 new
  served-row helpers).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- No `unsafe` was added, no dependency was added, and the default suite stays
  CPU-only with no model, device or network.

## The two cache rows (measured)

`tests` in `src/local_chat_api/served.rs` pin the format:

- `the_request_row_is_scoped_to_the_request`: the request row starts
  `residency-request: scope=request req=chatcmpl-probe`, never says
  `scope=cumulative`, and ends `window_bytes=`;
- `the_cumulative_row_is_unchanged_beside_the_request_row`:
  `CacheStats::line()` still starts `residency: scope=cumulative` and carries no
  `req=`, so the delta and the totals cannot be read as one row;
- `the_facts_carry_exactly_the_request_delta`: `cache_facts` and
  `request_facts` both report `file_bytes`, `cache_hits` and `cache_misses`
  equal to the same `since` values (2, 2, 8192 in the fixture), and fill nothing
  else.

The request row prints these keys, in `CacheStats::line()`'s order, restricted
to the keys that describe a delta:
`hits misses hit_bytes miss_bytes bytes_read fills evictions ssd_hits
ssd_hit_bytes demoted_ranges demoted_bytes promoted_ranges promoted_bytes
discarded_ranges discarded_bytes ssd_spilled_bytes ssd_reread_bytes
ssd_spill_events ssd_reread_events window_bytes`. The occupancy figures
(`used_bytes`, `budget_bytes`, `ssd_used_bytes`) are snapshot, not delta, and
are printed only by the cumulative row.

## Remaining gaps (NOT_RUN)

- **Real Qwen3.6 35B pack through the cached adapter: NOT_RUN.** The five
  synthetic rows in `tests/gguf.rs` need the exact packed range set and oracle,
  and they deliberately run with a zero-budget cache. A real-pack cache row
  needs the pinned 22,853,663,008-byte artifact and its tokenizer on the laptop
  test cell; owner: PT-0047 lead, next measured window.
- **Real MiniCPM5 pack through the cached graph: NOT_RUN.** It needs the pinned
  9,115,883,936-byte publisher pack; owner: PT-0047 lead.
- **Per-request cache rows: two rows, the join key reported as unknown.**
  `src/local_chat_api/served.rs` exports `request_line(delta, req)` (the
  request-scoped row), `report_request_cache(now, before, req)` (prints that row
  and the post-request cumulative row) and
  `request_facts(now, before, req)`, which prints both rows and returns the
  three served facts. The request row is `residency-request: scope=request
  req=<key> …`; the cumulative row is the unchanged `CacheStats::line()`,
  `residency: scope=cumulative …`. A request delta is therefore never printed
  under `scope=cumulative` — the defect recorded as N-04
  (`evidence/p42a-ram-tier.md:125`) — and the delta sits beside the totals, as
  requirement scenario 2 asks. Both rows print only when `served_recording()`
  is on (`RUSTILIO_PROFILE=1`), the same gate the two listeners already used.
  Both Qwen3.6 answer paths and the MiniCPM5 path pass `req = "-"`, the format's
  unknown: a `ChatBackend` does not see the request id, and inventing one would
  print a row the client harness cannot join. Reconcile at merge with the
  sibling's version of the same name; the call sites are
  `src/local_chat_api.rs:213` and `:240` and
  `src/local_chat_api/minicpm5.rs:82`. **A joinable row — the real request id on
  both rows — is NOT_RUN**: it needs `src/local_chat_api.rs:839`, inside
  `report_served`, which this partition does not own; owner: the served-row
  partition.
- **SSD configuration for a non-CUDA listener: NOT_RUN.** `ssd_path` and
  `ssd_bytes` live in the CUDA-only settings module, so the Qwen3.6 and
  MiniCPM5 CPU listeners can attach no SSD tier by configuration today; the
  tier works when a caller attaches one (`attach_ssd`) and the seam test does
  exactly that. Owner: the settings partition owner, not this one.
- **Device rows: NOT_RUN.** No GPU, driver, qualification or device-cell work
  was run and none is claimed. This partition's adapters are the CPU test
  surfaces.
- **File size.** `src/qwen36_generate.rs` is 294 lines (under the soft 300) and
  `tests/qwen36_tiered_reads.rs` is 281 lines (under the 600 test ceiling).
  `src/local_chat_api.rs` is 1,398 lines, the same length it had before this
  partition and under its 1,400 override: the facts helper moved to
  `served.rs` instead of growing the listener. `src/minicpm5_graph.rs` is 673
  lines, 13 fewer than the 686 it carried before this partition and well under
  its 700 override, because the identity block moved to
  `src/minicpm5_identity.rs`. `src/local_chat_api/served.rs` is 427 lines
  (under the 500 hard limit) after the row helpers and their three tests.
  `tests/gguf.rs` is **2,534 lines against a 2,500 override** [measured]:
  the file already measured 2,522 at the diff base, and this partition adds 12
  lines there — one five-line `quiet()` helper and the five
  `prepare_with_cache(…, quiet())` call sites, three of which stay one line and
  two of which rustfmt splits. The cap is not reachable from this diff: 34
  lines would have to come out of pre-existing synthetic rows, which would
  delete behavior this partition does not own. Reported for the lead's reasoned
  override rather than silently waived.
- **Reads outside the tier.** Identity and verified-pack hashing still stream
  the whole artifact outside the cache (`verify_bytes`) and MiniCPM5 identity
  does the same; that is the pre-existing verified-read contract, not a model
  read path, and it is reported separately.

## Closure row

`product-efficiency-16` is PARTIAL until independent review accepts this
record: the adapters are wired, the counters are proven on synthetic sources and
each request prints its own `scope=request` delta beside the unchanged
cumulative counters, while the real-pack rows, the joinable request id and the
non-CUDA SSD configuration remain NOT_RUN with named owners.

## Merge reconciliation with PT-0048 (2026-12-31)

`origin/main` at `4ff41bac5dffb76a60fb6282a24813643a45d8b0` carries PT-0048's
per-request cache attribution, which landed the row formatter this partition had
built locally. The two lanes are unified on main's formatter; no row builder is
duplicated.

- **One formatter.** `CacheStats::request_line(&self, req)` in
  `src/residency/stats.rs` is the only request-row builder. The local copy in
  `src/local_chat_api/served.rs` is deleted. Its key list, which is what the
  branch prints:
  `hits misses hit_bytes miss_bytes bytes_read fills evictions ssd_hits
  ssd_hit_bytes demoted_ranges demoted_bytes promoted_ranges promoted_bytes
  discarded_ranges discarded_bytes ssd_spilled_bytes ssd_reread_bytes
  ssd_spill_events ssd_reread_events window_bytes read_ahead_bytes`.
- **One reporter, two rows.** There is a single `report_request_cache(now,
  before, req)` in `served.rs`. It prints
  `now.since(before).request_line(req)` and then the real cumulative
  `now.line()`, both under `served_recording()`. The cumulative row is emitted
  from that shared helper for all three adapters, so no listener prints it
  itself.
- **Facts unchanged.** `request_facts(now, before, req)` fills exactly
  `file_bytes`, `cache_hits` and `cache_misses` from `CacheStats::since`, and
  `cache_facts(delta)` is the same mapping, so the served row is the same on
  both lanes.
- **One gate.** The Qwen3.8 listener (`src/local_chat_api/qwen35.rs`) printed
  its own cumulative row behind `hits + misses > 0` and then the request row.
  It now makes one call to the shared reporter, so its cumulative row is gated
  by `served_recording()` like the request row: a request that read nothing
  prints zeros rather than silence, and neither row can be printed twice.
- **Row count per request.** Exactly one `residency-request:` row and exactly
  one `residency: scope=cumulative` row, on all three adapters; pinned by
  `a_request_prints_one_delta_row_and_one_cumulative_row` and
  `the_rows_print_only_when_recording_is_on` in `served.rs`.
- **Counts after the merge** [measured]: `cargo test --locked` 375 passed, 0
  failed, 1 ignored; `cargo test --locked --all-features` 644 passed, 0 failed,
  138 ignored; `cargo clippy --locked --all-targets --all-features -- -D
  warnings` PASS; `cargo fmt --all -- --check` PASS; `.devgate` checksum verify
  OK (1,255 checked).
