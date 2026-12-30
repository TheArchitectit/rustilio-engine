# PT-0013: cancellation at segment boundaries, spill and re-read accounting, overrun fallback versus reject (SL-0014, TK-0055 through TK-0058)

Implementation revision: the commit on this work branch that carries this record.
This is synthetic CPU library and integration-test evidence, not independent
acceptance, a real owned-pack run, a throughput claim, a quality claim, or
device qualification.

## What the change adds (`inspected`)

- `src/residency/route.rs` (`product-efficiency-06`):
  - `Segment` and `Route` declare a run's read order with an immutable identity:
    each segment carries its id, tier, byte count and its declared `precision`
    and `layout` labels, plus the route's declared context length. Nothing in
    the module mutates a declaration.
  - `CancelToken` is a shared flag observed only in `RouteRun::advance`, the
    declared segment boundary: a requested cancel stops the run there, calls
    `release_all` and reports the next unstarted segment. A segment that
    started always finishes; the check is at the boundary, never mid-segment.
  - `TierLedger` charges GPU, RAM and SSD reservations and releases them,
    refusing an over-budget reservation with a `BudgetError` naming the tier.
    A run that stops (cancel or reject) releases every allocation it holds
    through `release_all`; the report keeps the completed and spilled counters
    after teardown.
  - `ensure_capacity` implements the post-admission overrun rule: when live
    usage would exceed the tier budget after admission it spills the run's
    oldest resident segment on that tier through the declared `SpillPolicy`
    until the request fits, and otherwise refuses. With no declared policy it
    rejects with `BudgetExhausted`; when the spill ceiling or spill-tier
    headroom cannot absorb the overrun, when the policy names the same tier, or
    when no resident segment is spillable, it rejects with `SpillUnavailable`
    naming the tier and the spill tier. Every taken fallback is recorded as
    `BudgetDecision::Fallback(FallbackAction::Spill { .. })`.
  - `declare_fallback` accepts only `FallbackCandidate::Spill`; a precision,
    layout, context or tensor-set reduction returns `IllegalFallback` with the
    named `IllegalReduction` and leaves the policy unchanged. `FallbackAction`
    has no variant that can carry a precision, layout, context or tensor-set
    change, so such a substitution cannot be recorded as a fallback.
  - `RouteRunReport` carries `completed_bytes`, `spilled_bytes`, `reread_bytes`,
    `released_bytes`, `live_bytes`, every decision, and one `SegmentRecord` per
    declared segment with its precision, layout, bytes and tier.
    `identity_preserved` re-checks the report against the declaration byte for
    byte: a fallback or a stop never substitutes any declared label.
  - `RouteRun::reread` moves one spilled segment's bytes back to its home tier,
    counting `reread_bytes`/`reread_events` on completion. It fails closed: an
    insufficient home-tier reservation, a re-read length that disagrees with
    the declaration, or a sink failure leaves the spill entry in place and
    counts nothing. Two `RouteRun`s sharing one `TierLedger` and one spill sink
    keep their own plans, cursors, counters and decisions.
- `src/residency/spill.rs` (`product-efficiency-06`):
  - `SpillStats` reports `spilled_bytes`, `reread_bytes`, `spill_events` and
    `reread_events`, each counted at the transfer itself.
  - `SpillSink` is the transfer seam: `spill` writes and counts, `reread` moves
    back and consumes the entry, `discard` drops an entry at teardown without a
    counted transfer. `SpillStore` implements it over any `Write + Read + Seek`
    sink (a real SSD file in the engine, an in-memory cursor in tests) with a
    duplicate-entry refusal, length checks and fail-closed errors.
- `src/residency/mod.rs` declares `pub mod route;` and `pub mod spill;`.

## Tests (`tests/residency_route.rs`, NOT_RUN — the lead's cargo battery runs this target)

| Test | Requirement covered | Observation |
| --- | --- | --- |
| `cancel_mid_route_stops_at_boundary_and_releases_allocations` | `product-efficiency-06` | After one GPU segment executes, a requested cancel stops the run at the next boundary with `StopReason::Cancelled` and the next segment named; the GPU, RAM and SSD ledger charges drop to zero, `released_bytes` equals the completed bytes, `live_bytes` is zero, and the remaining segments stay `NotStarted`. A repeated boundary keeps the terminal cancellation. |
| `cancel_before_first_boundary_allocates_nothing` | `product-efficiency-06` | An early cancel stops before the first segment, reports the first segment as next, allocates nothing and reports zero completed, released and live bytes. |
| `post_admission_overrun_spills_and_counts_transfer_bytes` | `product-efficiency-06` | A route admitting against a 400 B plan but running on a 300 B live RAM ledger spills its oldest resident segment to SSD: the ledger shows 250 B RAM and 100 B SSD, the store holds exactly 100 B, and the report carries `spilled_bytes=100`, the one `FallbackAction::Spill` decision, and `Executed { spilled: true }` for the victim. Store and run counters agree. |
| `overrun_without_declared_policy_rejects_naming_the_tier` | `product-efficiency-06` | With no declared policy the same overrun rejects with `BudgetExhausted { tier: Ram, requested 250, live 100, budget 300 }`, releases the held allocation, and records one `Reject` decision as the stop reason. |
| `overrun_past_spill_ceiling_rejects_with_spill_unavailable` | `product-efficiency-06` | A 50 B spill ceiling against a 100 B victim rejects with `SpillUnavailable` naming RAM and SSD, with the spill headroom reported; nothing is written to the store, no `Fallback` decision is recorded and the allocation is released. |
| `spill_tier_equal_to_home_tier_rejects_instead_of_spilling` | `product-efficiency-06` | A policy whose spill tier equals the home tier rejects with `SpillUnavailable` and zero headroom rather than spilling in place. |
| `reread_restores_bytes_after_another_session_released_its_share` | `product-efficiency-06` | A re-read with no home-tier room fails closed with `BudgetExhausted` and keeps the spill entry; after the interleaved session cancels and releases its 100 B, the re-read restores the exact bytes, consumes the entry, counts `reread_bytes=100` and flips the outcome to `Executed { spilled: false }`. A second re-read returns `NotSpilled`. |
| `every_reduction_is_refused_as_a_fallback_and_identity_is_kept` | `product-efficiency-06` | Precision, layout, context and tensor-set candidates each return `IllegalFallback` with the exact `IllegalReduction`, leaving the policy undeclared; a completed run keeps every segment's precision and layout labels and the declared context through `identity_preserved`. |
| `interleaved_sessions_keep_separate_plans_and_counters` | `product-efficiency-06` | Two runs sharing one ledger and sink keep separate run ids, completed bytes (300 vs 80), released and live counters; cancelling one stops only that run while the other still crosses its boundary and completes with its own 200 B, and the ledger settles at that run's 80 B GPU plus 120 B RAM. |
| `payload_length_mismatch_rejects_and_releases` | `product-efficiency-06` | A payload one byte short rejects with `LengthMismatch`, releases the tier charge and records the reject. |
| `spill_store_refuses_a_declared_length_mismatch` | `product-efficiency-06` | `SpillStore::spill` refuses three offered bytes against a declared four with `SpillError::LengthMismatch` before writing; the tier holds nothing and counts no spill. |

These tests exercise the whole cancellation, spill, re-read and fallback path
over a synthetic route and an in-memory spill sink. They prove the accounting
and identity rules the requirement states for that path; they do not measure
any real I/O or real run.

## Open gaps

- **Real SSD spill and re-read latency/throughput:** `NOT_RUN`
  (owner: device qualification lead; expiry: P5 qualification window; blocker:
  D-LI-05 approved hardware envelope and P5.1b/P5.2). The spill tier here is an
  in-memory cursor; no real NVMe transfer, fsync cost or page-cache effect is
  measured.
- **Spill wired into the serving loop:** `NOT_RUN`. The route/spill path is a
  library seam exercised by integration tests only; `src/local_chat_api/` does
  not yet construct a `RouteRun` or a `SpillStore`, and no live request has been
  cancelled or spilled. Wiring it is a later change.
- **Real mid-generation cancellation with live GPU/CPU allocations:** `NOT_RUN`.
  Cancellation is proven at the declared boundary over synthetic segment bytes,
  not against a tensor in flight, a CUDA allocation or a served request.
- **Pinned-pack overrun against the real Qwen4 lead cell or calibration cell:**
  `NOT_RUN` (blocker: repository default gates forbid model downloads and
  real-pack reads outside authorized windows). Budgets here are declared
  literals, not the P3.2a measured resource contract.
- **Full Rust battery (`cargo fmt --check`, `cargo test --locked`,
  `cargo clippy -D warnings`, release build):** `NOT_RUN` in this pass; the
  writer is forbidden to compile and the lead runs the gate battery. The new
  code and tests are `unverified` by the compiler until then.
- **Slices index pin for `product-efficiency-06`:** `openspec/slices/requirement-tasks.jsonl`
  records `spec_sha256` `fbfd470814ff66a893ffc2b9d247a6cc283591b6c1aa50e990094e8aa641f750` while the current spec hashes
  `9cd0d748d85afa967fb6287f4b5591003428084e9e058929133f65ebc2eef3d0`
  (`inspected`). The pin predates this partition and is intentionally frozen
  here; no gate enforces it and the slices index is not edited by this record.
- **Independent audit:** not yet dispatched; the lead schedules it. No checkbox
  in `tasks.md` is ticked by this evidence record.

## Local gate notes

- `python3 -B scripts/check-openspec-sync.py`: OK — 22 checked; sets, claims,
  route and traceability maps (`measured`).
- `python3 -B -m unittest tests.test_prevention`: 24 tests OK (`measured`).
- `python3 -B -m unittest tests.test_topology_hygiene`: 11 tests OK (`measured`).
- Citation policy: this is the Rust integration test `tests/citation_policy.rs`,
  not a Python module; `NOT_RUN` until the lead's Rust battery runs (`NOT_RUN`).
- `tests/residency_route.rs` (all eleven integration tests, including the new
  store length guard): `NOT_RUN` until the lead's Rust battery compiles and
  runs them (`NOT_RUN`).
