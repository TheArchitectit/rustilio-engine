# PT-0012: checked row gathers, amplification traces and separated expert/row policies (SL-0014, TK-0050 through TK-0054)

Implementation revision: the commit on this work branch that carries this record.
This is synthetic CPU library and integration-test evidence, not independent
acceptance, a real owned-pack run, a throughput claim, a quality claim, or
device qualification.

## What the change adds (`inspected`)

- `src/residency/gather.rs` (`product-efficiency-07`, `product-efficiency-08`,
  `product-efficiency-09`, `product-efficiency-10`, `product-efficiency-11`):
  - `TableDescriptor` validates `(id, family, offset, nbytes, row_bytes, rows, backing_bytes)`
    and rejects zero dimensions, overflow, tensor-span overflow, and backing-extent
    overflow before any read.
  - `TableDescriptor::resolve_row` resolves every row ID to a checked
    `(table_id, row_id, byte_start, byte_len)` tuple and fails closed with
    `GatherError::OutOfRange` (naming table, row ID, row count and boundary) or
    `GatherError::PaddingOrBoundary` before touching the underlying reader.
  - `RowGatherer` supports `GatherMode::BoundedPageWindow` (with explicit
    `allow_split` vs fail-closed `WindowTooSmall`) and `GatherMode::VerifiedMapping`
    (rejecting unverified mappings with `UnverifiedMapping`, bounding working-set
    bytes, and accounting for page + read-ahead traffic separately from rows
    returned). Neither mode promotes a tall table whole by default;
    `check_no_whole_promotion` refuses explicit promotion above budget.
  - `GatherTrace` records `route`, `table_id`, `initial_cache_state`,
    `total_requests`, `distinct_rows`, `logical_requested_bytes`,
    `distinct_useful_bytes`, `physical_bytes_read` (`Observed(u64)` or
    `Unavailable`), `fetch_count`, `coalesced_spans`, `page_hits`, `page_misses`,
    `read_ahead_bytes_fetched`, and `whole_table_promoted`.
    `GatherTrace::io_amplification()` computes `physical_bytes_read / distinct_useful_bytes`
    and returns `None` on zero denominator or unavailable physical counters
    (never estimated).
  - `reference_read_rows` supplies an independent uncached row reader returning
    the same typed out-of-range error; `GatherParityGate` compares engine rows
    against the independent reference and disables the table family permanently
    on any disagreement or substituted row before graph use.
- `src/residency/policy.rs` (`product-efficiency-07`, `product-efficiency-08`,
  `product-efficiency-12`):
  - `SplitPlacementPlan` requires separate `RowTablePolicy` and
    `ExpertBankPolicy` (rejecting missing policies before allocation) with
    independent mutators `set_row_coalescing_window` and `set_expert_read_ahead`
    that leave the other policy unchanged.
  - `SharedPolicyCache` accounts per-expert packed sub-tensors (`ExpertSubtensor`,
    `ExpertRouteTrace`) separately from row-table page fetches while reporting
    cross-policy evictions on both counter sets.
  - Declared tall-table geometry helpers exercise Qwen4 (`14,080,315,392 B`,
    `88 B` per `Q5_0` row) and Flash-Next (`38,400,184,320 B` `Q5_1` at `120 B`/row
    and `32,000,153,600 B` `Q4_1` at `100 B`/row) without whole-table allocation
    while `check_full_plan_envelope` keeps the Flash-Next 3-shard full plans
    (`94,525,391,424 B` / `93,944,958,144 B`) rejected against the ratified
    15 GiB GPU + 52 GiB RAM envelope.

## Tests (`tests/residency_gather.rs` and `tests/residency_policy.rs`, `measured`)

| Test | Requirements covered | Observation |
| --- | --- | --- |
| `random_versus_contiguous_rows_match_bytes_and_record_spans` | `product-efficiency-07`, `product-efficiency-10`, `product-efficiency-11` | Identical row bytes across contiguous, same-page random (tie at 1 fetch), and spread random orders with exact recorded `coalesced_spans`. |
| `straddling_88_byte_row_bounded_page_window_and_verified_mapping` | `product-efficiency-07`, `product-efficiency-08` | 88-byte row at offset 4,080 straddles two 4 KiB pages; returns exact 88 B, accounts for both pages + read-ahead; 4 KiB window rejects when `allow_split=false` (0 reads) and splits cleanly when `allow_split=true`; unverified mapping rejected. |
| `out_of_range_and_padding_rows_fail_closed_before_read` | `product-efficiency-07` | Out-of-range row ID and trailing tensor padding range fail closed with zero underlying reads and name table, row/offset, and boundary. |
| `independent_reference_parity_repeats_and_mismatch_disables_family` | `product-efficiency-09` | Repeated IDs return identical bytes with `distinct_rows=3` reported separately from `total_requests=6`; out-of-range error matches independent reference with zero reads; injected zero-substituted row triggers `ReferenceMismatch` and disables the table family. |
| `cold_then_warm_amplification_and_unavailable_ratios` | `product-efficiency-10`, `product-efficiency-11` | Cold and warm runs report equal logical/distinct bytes, actual physical bytes (`12288 B` cold, `0 B` warm), exact ratios (`46.545x`, `0.0x`), and `None` for zero denominator and unavailable physical counters. |
| `expert_bank_and_row_table_policies_stay_independent_with_shared_cache_counters` | `product-efficiency-12` | Missing row or expert policy rejected before allocation; mutating one window leaves the other policy unchanged; Qwen4 (8/256), Flash-Next (10/512) and DeepSeek (6/384) expert routes record per-expert packed ranges and shared-cache evictions separately from row pages. |
| `qwen4_and_flash_next_tall_table_geometries_never_promote_whole_table` | `product-efficiency-07`, `product-efficiency-08`, `product-efficiency-12` | Qwen4 14.08 GB (88 B/row) and Flash-Next 38.40 GB (120 B/row) / 32.00 GB (100 B/row) sparse geometry gathers stay under the 64 KiB working-set budget with `whole_table_promoted=false`, while Flash-Next full 3-shard plans stay rejected. |

## NOT_RUN boundaries

- **Real owned-table gather execution:** `NOT_RUN` (owner: engine/measurement lead;
  expiry: next real-pack P4.2/P5 qualification window; blocker: repository default
  gates forbid model downloads and real-pack reads outside authorized windows).
- **Real SSD/NVMe latency, OS page-cache telemetry, and GPU residency:** `NOT_RUN`
  (owner: device qualification lead; expiry: P5 qualification window; blocker:
  D-LI-05 approved hardware envelope and P5.1b/P5.2).
- **Optional `.devgate/` AIGGP overlay:** `NOT_RUN` when absent in a clean clone
  (per `O-REV-2`, never a pass and never a waiver).
- No checkbox in `tasks.md` is ticked by this evidence record; the independent
  post-commit audit owns task ticks.

## Local gate notes (`inspected` / `measured`)

- `rustc 1.100.1`: `cargo fmt --all -- --check`, `cargo test --locked`,
  `cargo test --locked --all-features`, `cargo build --locked --release --all-features`,
  and CPU fixtures (`bigram`, `residual`, `contextual`) all pass (`measured`).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: zero warnings
  in all `PT-0012` files; three pre-existing unmodified files (`src/gguf.rs:141`,
  `src/graph_state/executors/qwen35.rs:411`, `src/oracle/config.rs:190`) trigger the
  newer `clippy::manual_is_multiple_of` lint under `rustc 1.100.1`. Passing
  `-A clippy::manual_is_multiple_of` compiles cleanly with zero warnings (`inspected`).
- `scripts/check-openspec-sync.py`, `scripts/slice_partitions.py --registry-ref HEAD check`,
  `tests/test_prevention.py`, and `tests/test_topology_hygiene.py` all pass (`measured`).
  In `tests/gen_floors.py`, 16/17 Python suites pass; `test_slices_tracker` has two
  pre-existing failures at scope commit `fa6a7ef` (`21 != 20` and `minicpm5-packed-moe: 0`)
  unrelated to `PT-0012` (`inspected`).
- `scripts/check-release.py`: `main` at scope commit `fa6a7ef` sits at
  `count=4 limit=5 remaining=1` since `v0.1.0-alpha.47`; adding the partition commit
  on the work branch moves the branch to `count=5` (no tag is cut on a work branch
  per `COLLABORATION.md`).
