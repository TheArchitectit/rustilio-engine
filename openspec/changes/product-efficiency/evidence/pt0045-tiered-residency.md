# PT-0045 evidence: RAM and SSD tiers in the served path

Recorded 2026-12-31 on the laptop test cell (RTX 3050 Ti, 4 GiB nominal;
CUDA reports 3.61 GiB). This record supports
`product-efficiency:product-efficiency-14`. It is a tiering and locality
result, not a P5 qualification, a real-NVMe latency claim or a claim that the
whole model is placed across tiers.

## Design (tasks 9.1–9.3)

- `src/residency/mod.rs` is now a small module root. The cache, plan, SSD tier
  and counters live in `cache.rs`, `plan.rs`, `ssd.rs` and `stats.rs`, all
  under the 500-line source limit.
- `cache.rs` keeps the bounded RAM range cache. Eviction demotes the victim to
  the SSD tier when one is attached; a RAM miss first looks for an SSD entry
  covering the requested range, promotes it, and only reads the artifact on a
  miss in both tiers. A read that starts inside a demoted window promotes that
  window and serves the requested slice, not just an exact start-key match.
- `ssd.rs` is a file-backed `SpillStore<File>` with a byte ceiling and an
  explicit entry map. Demotion writes once, promotion consumes the entry, and
  overlapping stale entries are discarded before a new fill. The file is
  truncated at attach: a previous process's entries are not a valid cache.
  Before a write would push the physical file past the ceiling, live entries
  are compacted into a fresh file, so the declared budget bounds both logical
  occupancy and file length. Compaction writes the replacement beside the old
  file, so the filesystem needs temporary headroom up to twice the ceiling.
- Fail-closed behavior: a demotion that would exceed the ceiling, or a write
  error, reinserts the range in RAM and returns the error. The read fails; the
  bytes do not disappear. Promotion makes room before consuming the SSD entry,
  so a failed eviction cannot drop it.
- Counters: logical demotions, promotions and discards reconcile with live SSD
  occupancy (`demoted - promoted - discarded = ssd_used_bytes`). The tier's own
  `SpillStats` are also surfaced as physical transfer counters, which include
  compaction rewrites and therefore need not equal logical demotion bytes.
- `packed_generate.rs` now builds one `CachedReader` for preparation, so the
  head and decoder weight reads are counted in the same tier as session reads.
- `settings.rs`, `chat.json`, the web settings page and the installer docs
  carry `ssd_path` and `ssd_bytes`. The pair is validated together; the tier
  is disabled by default. `TierPlan` prints the declared SSD budget.

## Correctness (measured)

- `cargo test --locked --all-features`: 626 passed, 0 failed.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- `tests/residency_cache.rs`: 19 tests, including exact demotion/promotion,
  promotion of a read that starts inside a demoted window, the full-SSD
  fail-closed case, a non-zero SSD plan budget, and a churn test that keeps
  the spill file within its ceiling while the logical counters reconcile.
  The pre-existing cache and plan tests moved there unchanged.
- `src/residency/ssd.rs` adds a fault-injection test proving an SSD write
  failure leaves the range resident and fails the read.
- `tests/tiered_prepare.rs` is tracked live-lane row LQ-022. The test uses
  `live_lane::acquire`, which verifies the artifact's size and SHA-256 before
  the path is used. On the laptop with the pinned Qwen3.8 2B Q6_K artifact,
  preparation reads are counted, the small RAM budget demotes to SSD, and the
  final hidden rows with the tier on and off are exactly equal. Result: 1
  passed in 5.66 s.
- The wrapped cargo/fixture gate (`scripts/rebuild.py` around fmt, both test
  suites, Clippy, release build, the three CPU fixtures, installer tests and
  the partition check) passed at nvdriver
  `226500de74d71e7e3085bc46fce90f87ea554241`, Rust 1.101.0 [measured].
- The default suite remains CPU-only and needs no model or device.

## Laptop observations (measured)

### Preparation and demotion

With `RUSTILIO_CACHE_RAM_BYTES=67108864`, a 4 MiB window and a 4 GiB SSD
ceiling, the plan printed:

```
placement-plan: gpu_bytes=1543234560 gpu_scratch_bytes=8941600 ram_cache_budget_bytes=67108864 ssd_backing_bytes=4294967296 artifact_bytes=1595361536 window_bytes=4194304 reject_threshold_bytes=5905310720
```

After one 256-token request the cumulative line included:

```
hits=4951 misses=483 bytes_read=2025848832 fills=483 evictions=54
used_bytes=67108864 demoted_ranges=54 demoted_bytes=226492416
ssd_used_bytes=213909504
```

The preparation reads are in `bytes_read`; the RAM tier demoted 54 ranges
(226,492,416 bytes) to the SSD tier. This workload did not re-read those
ranges, so it recorded no SSD hits.

### Promotion on a smaller RAM budget

With `RUSTILIO_CACHE_RAM_BYTES=8388608`, a 64 KiB window and the same SSD
ceiling, two prompts produced:

```
hits=137 misses=5169 bytes_read=1550721024 fills=5169 evictions=5104
used_bytes=8134656 ssd_hits=100 ssd_hit_bytes=660672
demoted_ranges=5104 demoted_bytes=1592233984
promoted_ranges=100 promoted_bytes=57409536 ssd_used_bytes=1527865344
discarded_ranges=44 discarded_bytes=6959104
ssd_spilled_bytes=1592233984 ssd_reread_bytes=57409536
ssd_spill_events=5104 ssd_reread_events=100
```

and after the second prompt:

```
hits=191 misses=5215 bytes_read=1550786560 fills=5215 evictions=5152
used_bytes=8003584 ssd_hits=145 ssd_hit_bytes=736272
demoted_ranges=5152 demoted_bytes=1627164672
promoted_ranges=145 promoted_bytes=92143616 ssd_used_bytes=1527996416
discarded_ranges=45 discarded_bytes=7024640
ssd_spilled_bytes=1627164672 ssd_reread_bytes=92143616
ssd_spill_events=5152 ssd_reread_events=145
```

The SSD tier served 100 then 145 reads (660,672 then 736,272 bytes) that
would otherwise have gone to the artifact. The counters reconcile:
1,592,233,984 demoted - 57,409,536 promoted - 6,959,104 discarded =
1,527,865,344 live bytes after the first prompt, and
1,627,164,672 - 92,143,616 - 7,024,640 = 1,527,996,416 after the second
[arithmetic]. The first run's zero SSD hits are retained as a negative
result: exact start-key lookup did not match reads that landed inside a
demoted window. The covering-range lookup fixed it, and the unit test
`a_read_inside_a_demoted_window_promotes_that_window` pins that behavior.

The service was restored to its prior `chat.json` and `engine.env` after the
runs, and the temporary SSD file was left outside the repository.

## Remaining gaps

- This is a read-cache tier, not a per-tensor placement policy. CUDA still
  retains the packed projections and tied head after preparation; the tier
  carries preparation reads and the per-token embedding reads. Choosing which
  tensors stay on the device is the next placement step.
- No real-NVMe latency or endurance claim is made. The SSD file is on the
  laptop's local filesystem; the numbers above are locality counters, not a
  storage benchmark.
- Per-route/per-segment attribution and cancellation at tier boundaries remain
  open. Qwen3.6's adapter is still uncached.
- No device, driver or P5 qualification claim is made.