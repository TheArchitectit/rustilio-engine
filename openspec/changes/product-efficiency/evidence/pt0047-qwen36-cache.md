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
  (`served::request_facts`), so the listener file did not grow.
  `src/local_chat_api/minicpm5.rs` threads the cache into the CPU listener and
  counts preparation through the same handle.
- The pinned MiniCPM5 identity — `PACK_BYTES`, `PACK_SHA256`,
  `REPOSITORY_COMMIT`, `Identity`, `Identity::measure`, `require_pinned` and
  `verify_identity` — moved unchanged into the new `src/minicpm5_identity.rs`
  (77 lines, `// spec: product-efficiency-16`) because the graph module was
  already over its ceiling. `minicpm5_graph` re-exports every moved name, so
  `minicpm5_graph::Identity`, `minicpm5_graph::PACK_BYTES` and
  `minicpm5_graph::verify_identity` keep working for the tests and the
  listener. It is a move, not a rewrite: the pin and the refusal are the same
  bytes.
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
cache, is on the adapter's path: `bytes_read + ssd_hit_bytes + hit_bytes`
equals the requested bytes, so no byte is served both by the artifact and the
tier. The earlier version of that assertion compared `bytes_read` with
`hit_bytes + miss_bytes` and failed (`bytes_read=65536` against `131072`): a
miss served by the SSD tier is still a miss, and its bytes are counted in
`ssd_hit_bytes`, not in `bytes_read`. The corrected assertion records that
semantics as a negative result kept in the test.

## Correctness (measured)

- `cargo test --locked`: 368 passed, 0 failed, 108 suites.
- `cargo test --locked --all-features`: 634 passed, 0 failed, 108 suites (626
  before this partition, plus the 8 new rows).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- `cargo fmt --all -- --check`: PASS.
- No `unsafe` was added, no dependency was added, and the default suite stays
  CPU-only with no model, device or network.

## Remaining gaps (NOT_RUN)

- **Real Qwen3.6 35B pack through the cached adapter: NOT_RUN.** The five
  synthetic rows in `tests/gguf.rs` need the exact packed range set and oracle,
  and they deliberately run with a zero-budget cache. A real-pack cache row
  needs the pinned 22,853,663,008-byte artifact and its tokenizer on the laptop
  test cell; owner: PT-0047 lead, next measured window.
- **Real MiniCPM5 pack through the cached graph: NOT_RUN.** It needs the pinned
  9,115,883,936-byte publisher pack; owner: PT-0047 lead.
- **Per-request cumulative residency line: wired, with the id reported as
  unknown.** `src/local_chat_api/served.rs` now exports
  `report_request_cache(stats: &CacheStats, req: &str)` (gated by
  `served_recording()`) and `request_facts(delta: &CacheStats, req: &str)`,
  which prints the request's own cache row and returns the three served facts.
  Both Qwen3.6 answer paths and the MiniCPM5 path call `request_facts` with
  `req = "-"`, the format's unknown: a `ChatBackend` does not see the request
  id, and inventing one would print a row the client harness cannot join.
  Reconcile at merge with the sibling's version of the same name; the call
  sites are `src/local_chat_api.rs:213` and `:240`. A joinable row needs the
  real id at `src/local_chat_api.rs:839`, inside `report_served`, which this
  partition does not own.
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
  `src/minicpm5_identity.rs`. `src/local_chat_api/served.rs` is 335 lines
  (under the 500 hard limit) after the two additive helpers.
- **Reads outside the tier.** Identity and verified-pack hashing still stream
  the whole artifact outside the cache (`verify_bytes`) and MiniCPM5 identity
  does the same; that is the pre-existing verified-read contract, not a model
  read path, and it is reported separately.

## Closure row

`product-efficiency-16` is PARTIAL until independent review accepts this
record: the adapters are wired and the counters are proven on synthetic
sources, while the real-pack rows, the cumulative per-request line and the
non-CUDA SSD configuration remain NOT_RUN with named owners.
