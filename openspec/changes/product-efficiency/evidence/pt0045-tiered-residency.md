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
- Fail-closed behavior: a demotion that would exceed the ceiling, or a write
  error, reinserts the range in RAM and returns the error. The read fails; the
  bytes do not disappear.
- `packed_generate.rs` now builds one `CachedReader` for preparation, so the
  head and decoder weight reads are counted in the same tier as session reads.
- `settings.rs`, `chat.json`, the web settings page and the installer docs
  carry `ssd_path` and `ssd_bytes`. The pair is validated together; the tier
  is disabled by default. `TierPlan` prints the declared SSD budget.

## Correctness (measured)

- `cargo test --locked --all-features`: 622 passed, 0 failed.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- `tests/residency_cache.rs`: 17 tests, including exact demotion/promotion,
  promotion of a read that starts inside a demoted window, and the
  full-SSD fail-closed case. The pre-existing cache and plan tests moved there
  unchanged.
- A temporary live-lane harness (not committed, so the default suite stays
  CPU-only) ran on the laptop with the pinned Qwen3.8 2B Q6_K artifact:
  preparation reads are counted, the small RAM budget demotes to SSD, and the
  final hidden rows with the tier on and off are exactly equal. Result: 1
  passed in 5.66 s.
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
ssd_backing_bytes=213909504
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
promoted_ranges=100 promoted_bytes=57409536 ssd_backing_bytes=1527865344
```

and after the second prompt:

```
hits=191 misses=5215 bytes_read=1550786560 fills=5215 evictions=5152
used_bytes=8003584 ssd_hits=145 ssd_hit_bytes=736272
demoted_ranges=5152 demoted_bytes=1627164672
promoted_ranges=145 promoted_bytes=92143616 ssd_backing_bytes=1527996416
```

The SSD tier served 100 then 145 reads (660,672 then 736,272 bytes) that
would otherwise have gone to the artifact. The first run's zero SSD hits are
retained as a negative result: exact start-key lookup did not match reads that
landed inside a demoted window. The covering-range lookup fixed it, and the
unit test `a_read_inside_a_demoted_window_promotes_that_window` pins that
behavior.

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