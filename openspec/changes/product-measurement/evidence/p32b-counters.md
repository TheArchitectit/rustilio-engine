# P3.2b Evidence — Physical Occupancy, Hardlink Dedupe, and Tier Counters

**Status:** Working record for partition `PT-0008` (`SL-0012`, Sprint `P3.2b`). No task box in `tasks.md` is ticked by this file; independent post-commit review owns task signoff.
**Owned requirements:** `product-measurement-04`, `product-measurement-13`.
**Owned tasks:** `TK-0033` (`2.6`), `TK-0034` (`2.8`).
**Evidence vocabulary (O-REV-4):** `measured`, `inspected`, `inferred`, `unverified`. `NOT_RUN` is a gate disposition, never an evidence class.
**Scope note:** This slice implements the CPU-verifiable physical occupancy accounting module, backing-file `(dev, ino)` deduplication, shared CPU/GPU pool fail-before-allocation check, long-context step tracker, and fail-closed missing-counter snapshot builder. It makes no real-model fit, hardware capacity, quality, or performance claim.

---

## 1. Counter Schema and Observation Points (`TK-0033` / `2.6`)

Implementation: `src/graph_state/occupancy.rs` and `src/graph_state/occupancy_types.rs` (exported via `src/graph_state/mod.rs`).

| Counter / Field | Type | Mapping | Fail-Closed Rule |
| --- | --- | --- | --- |
| `pool` | `PhysicalPool` (`Gpu`, `Ram`, `Ssd`, `SharedCpuGpu`) | Maps from `graph_state::admission::Tier` plus unified pool | Per-pool accounting only; nominal pools are never summed |
| `budget_bytes` | `CounterReading<u64>` | Usable tier budget from P3.2a / `residency::CacheStats::budget_bytes` | `Missing` rejects snapshot (`OccupancyError::MissingCounter`), never `0` |
| `physical_bytes` | `CounterReading<u64>` | Distinct live allocations, replicas, staging buffers, resident cache pages | Virtual mappings contribute `0` physical bytes; unproven sharing charged conservatively |
| `logical_referenced_bytes` | `CounterReading<u64>` | Sum of all referenced regions including aliases, sharing, virtual maps | Reported beside `physical_bytes`; `reject_logical_as_physical` rejects the verbatim substitution of this reading for `physical_bytes` when the two differ (it does not enumerate other mis-reports) |
| `bytes_read` | `CounterReading<u64>` | Physical bytes read since start (`residency::CacheStats::bytes_read`) | `Missing` rejects snapshot |
| `hits` / `misses_or_faults` | `CounterReading<u64>` | Bank/page hit and miss/fault counts (`residency::CacheStats`) | `Missing` rejects snapshot |
| `peak_physical_bytes` / `steady_physical_bytes` | `CounterReading<u64>` | High-water and steady physical occupancy | Rejects if `peak < steady` or either is `Missing` |
| `observation_point` | `ObservationPoint` | `AfterPrepare`, `BeforePrefill { step_tokens }`, `DecodeStep { step_tokens }`, `SteadyState { step_tokens }`, `Named` | Every snapshot carries an explicit lifecycle label |
| `ambiguities` | `Vec<AmbiguityFlag>` | Unproven shared page-cache or zero-copy aliases | Any non-empty ambiguity list forces `conservative_headroom_bytes() == None` |

### Mapping to P1.1 Identity and P4 Residency

- **P1.1 identity:** `BackingInventory::record_identity` (`src/graph_state/occupancy.rs:45`) consumes the `FileIdentity::residency() -> (dev, ino)` supply (`src/artifact/mod.rs:330`) and `identity.len`. Multiple hardlink aliases on the same `(dev, ino)` collapse to one backing file in `unique_file_count()` and `physical_storage_bytes()` (an apparent-length sum from `identity.len`; allocated blocks are not measured), while `logical_alias_bytes()` records the un-deduplicated alias sum and `record_access(dev, ino)` tracks accesses independently of path alias count.
- **P4 residency:** `TierSnapshot::from_residency_cache` (`src/graph_state/occupancy.rs:240`) maps the `CacheStats` supply (`src/residency/mod.rs:74`: `budget_bytes`, `used_bytes`, `bytes_read`, `hits`, `misses`) directly into a validated `PhysicalPool::Ram` snapshot with explicit peak occupancy, logical referenced bytes, observation point, and ambiguity flags.

---

## 2. Verification Proofs (`measured` — Synthetic CPU & Filesystem Tests)

Command: `cargo test --locked --test resource_occupancy` (`src/graph_state/occupancy.rs`, `tests/resource_occupancy.rs`).

| Test | Requirement | What It Proves | Label |
| --- | --- | --- | --- |
| `normal_snapshot_separates_physical_and_logical_with_io_and_observation_point` | `product-measurement-04` | Real `RangeCache` + `CachedReader` produces `hits=1`, `misses=1`, `bytes_read=4096`, `physical=4096`, `logical=65536`, `observation_point=decode_step@4096`, headroom `24576 B`, and rejects the verbatim offer of the logical reading as physical occupancy when the two differ. | `measured` |
| `same_inode_two_paths_dedupes_storage_while_charging_two_device_buffers` | `product-measurement-04`, `product-measurement-13` | Real `std::fs::hard_link` + `HeldArtifact::open` collapses 3 aliases of one 16 KiB inode into `unique_file_count=1` and `physical_storage_bytes=16384` (apparent length), tracks 5 accesses independently of 3 aliases, charges two distinct 8 KiB `DeviceReplica` buffers as `16384 B` physical on `Gpu`, and keeps a 16 KiB `VirtualMapping` out of physical occupancy (`logical=32768 B`). | `measured` |
| `shared_page_cache_proven_dedupes_while_unproven_is_flagged_and_excluded_from_headroom` | `product-measurement-04`, `product-measurement-13` | Proven shared 4 KiB page is counted once (`proven_shared_deduped_bytes=4096`); unproven shared 8 KiB page is charged conservatively, emits an `AmbiguityFlag`, and yields `conservative_headroom_bytes() == None`. | `measured` |
| `shared_cpu_gpu_pool_overcommit_and_unproven_sharing_refuse_before_allocation` | `product-measurement-13` | On a 16 MiB `SharedCpuGpu` pool: (1) 9 MiB CPU staging + 9 MiB GPU weights + 2 MiB concurrent request state refuses before allocation (`20 MiB > 16 MiB`); (2) two 10 MiB buffers with unproven sharing refuse (`20 MiB > 16 MiB`); (3) 10 MiB resident + 64 MiB `VirtualMapping` is admitted with `physical=10 MiB`, `logical=74 MiB`. | `measured` |
| `long_context_step_reevaluation_tracks_peak_and_steady_across_declared_steps` | `product-measurement-04`, `product-measurement-13` | `StepScheduleTracker` re-evaluates counters across declared steps `2048`, `4096`, `8192`, `32768` and identifies peak occupancy at `decode_step@32768`. | `measured` |
| `missing_counter_rejects_snapshot_instead_of_reading_zero` | `product-measurement-04` | `CounterReading::Missing("bytes_read")` and `CounterReading::Missing("peak_physical_bytes")` fail closed with `OccupancyError::MissingCounter` instead of defaulting to `0`. | `measured` |

---

## 3. Resource Snapshots & Ambiguity Notes Per Available Path (`TK-0034` / `2.8`)

| Path / Cell | Disposition | Snapshot / Ambiguity Note | Blocker | Owner | Expiry |
| --- | --- | --- | --- | --- | --- |
| Synthetic CPU residency + filesystem fixture (`tests/resource_occupancy.rs`) | `PASS` (`measured`) | RAM cache `physical=4096 B`, `logical=65536 B`, `bytes_read=4096 B`, `hits=1`, `misses=1`, `peak=8192 B`, `steady=4096 B` at `decode_step@4096`; zero ambiguity on proven fixture, explicit `AmbiguityFlag` and `headroom=None` when page-cache sharing is unproven. | none | resource writer | n/a |
| WC-03 Calibration (`Qwen3.8-2B Q6_K`, CPU / Class R) | `NOT_RUN` | No live model weight file or approved Class R measurement cell in this CPU-only partition. Ambiguity note: Linux page-cache sharing across readers remains `UnprovenShared` until observed with explicit residency probes (`mincore` / cgroup RSS). | Owned calibration artifact + Class R cell run (`P3.1b` / `P1.2` integration) | architect | 2027-03-31 |
| WC-01 Daily (`Qwen4-35B-A3B`, 16 GiB Ada Class R cell) | `NOT_RUN` | No approved GPU host/window (`D-LI-05` undecided) and no P4.2/P1.2 runtime placement execution in this partition. Ambiguity note: host page-cache vs device staging overlap must be flagged `UnprovenShared` until proven by driver counters. | `D-LI-05` (GPU host, window and safety undecided) + P1.2/P4.2 live cell | architect | 2027-03-31 |
| WC-02 Second graph (`Muse`) & WC-04 Beyond-memory (`Flash-Next`) | `NOT_RUN` | No live model execution in this CPU-only partition. | P1.2 graph integration + `D-LI-05` approved measurement cell | architect | 2027-03-31 |

---

## 4. Local Gate Notes (`inspected` / `measured`)

- `rustc 1.100.1`: all 6 integration tests in `tests/resource_occupancy.rs` plus full `cargo test --locked` and `cargo test --locked --all-features` pass (`measured`).
- `scripts/check-openspec-sync.py`, `scripts/slice_partitions.py --registry-ref HEAD check`, `tests/test_prevention.py`, and `tests/test_topology_hygiene.py` all pass (`measured`). In `tests/gen_floors.py`, 16/17 Python suites pass; `test_slices_tracker` has two pre-existing failures at scope commit `fa6a7ef59f8267f82967a2d15ecfabdbd0ca2a3f` (`21 != 20` and `minicpm5-packed-moe: 0`) unrelated to `PT-0008` (`inspected`).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: zero warnings in any file touched by `PT-0008` (`src/graph_state/mod.rs`, `src/graph_state/occupancy.rs`, `tests/resource_occupancy.rs`). Under `rustc 1.100.1`, three pre-existing unmodified files (`src/gguf.rs:141`, `src/graph_state/executors/qwen35.rs:411`, `src/oracle/config.rs:190`) trigger the newer `clippy::manual_is_multiple_of` lint; running with `-A clippy::manual_is_multiple_of` passes with zero warnings (`inspected`).
- `scripts/check-release.py`: `main` at scope commit `fa6a7ef59f8267f82967a2d15ecfabdbd0ca2a3f` sits at `count=4 limit=5 remaining=1` since `v0.1.0-alpha.47`; adding the partition commit on the work branch moves the branch to `count=5` (no tag is cut on a work branch per `COLLABORATION.md`).

Correction, 2026-12-29 (PT-0023 audit): the mapping bullets above originally attributed `record_identity` to `src/artifact/mod.rs` and the snapshot mapping to `src/residency/mod.rs`. Both are implemented in `src/graph_state/occupancy.rs` (`:45` and `:240`, verified at this head); the artifact and residency modules supply `FileIdentity::residency` (`src/artifact/mod.rs:330`) and `CacheStats` (`src/residency/mod.rs:74`).
