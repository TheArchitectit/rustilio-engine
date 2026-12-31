# PT-0046 evidence: per-tensor placement feeds the RAM and SSD tiers

Recorded 2026-12-31 in a CPU-only integration worktree on the laptop host. This
record supports `product-efficiency:product-efficiency-15`, tasks 10.1–10.4. It
is a placement-declaration and row-parity result. It is not a P5 qualification,
a device-memory measurement or a claim that any model runs under a bounded
device budget on hardware.

## Design (task 10.1)

- `src/residency/placement.rs` holds the cross-model type. `PlacementSet`
  names tensors by their artifact names verbatim, `tier_of` answers `None` for a
  name the set does not place (an unknown tier, never a default), and
  `gpu_bytes` sums the device entries off the header index. The module carries
  no model facts and no Qwen3.8 constants.
- `PlacementSet::admit_within(candidates, budget)` fills the declared candidates
  widest first, ties broken by name, and stops at the first tensor the remaining
  budget cannot hold, so the admitted set is a prefix of that order and no
  streamed tensor is wider than an admitted one. Iteration over the set itself
  is alphabetical; the fill order is a rule, not a read order.
- `src/packed_decoder.rs` owns the one model fact the derivation needs:
  `retainable_weights` is every Q6_K tensor of base blocks `0..24` plus the tied
  head, and `device_placement(index, retains_packed_q6k, budget)` fills it.
  `device_weights_bytes` is now the sum of the same list, so the aggregate
  figure and the placement cannot disagree. A backend that cannot retain packed
  Q6_K keeps no weight row, so its derivation uses a zero device budget and
  places every retainable tensor on the RAM tier: the run streams the artifact
  instead of handing the loader an empty set that fails each projection as
  "not placed by the declared set".
- The device budget is declared, not assumed: `RUSTILIO_DEVICE_WEIGHTS_BYTES`
  (in bytes) bounds the device set, and an absent override derives the set
  without a weight ceiling. A malformed figure is refused, never read as
  unbounded.
- `ProjectionStorage` gained `Placed(&PlacementSet)` and lost the constant
  packed-Q6_K predicate (`PackedOrFile`) and its unused `FileBacked` variant. A
  placed tensor is retained only where the set says `Gpu`, and a placed name the
  set does not hold is refused by name. A non-Q6_K tensor declared on the device
  is refused instead of having a precision or layout substituted for it.
- The tied head consults the same set: `PreparedLmHead::bind_placed` retains the
  vocabulary matrix only where the set places `token_embd.weight`, and otherwise
  leaves it to the existing streaming logits path. A backend that keeps the
  packed rows but cannot stream them under the retained arm's kernel is refused
  at bind time, by name, before the head is read. `bind_resident` derives the
  same placement the decoder derives.
- The prepare chain threads one set: `FileBackedQwen35::prepare_with_placement`
  → `PreparedBaseDecoder::prepare_file_backed_placed` / `bind_placed`. The
  unchanged entry points (`prepare`, `prepare_file_backed`, `bind_resident`)
  derive the placement from the backend and the declared budget, so no existing
  caller had to change its signature.
- The served path (`src/local_chat_api/qwen35.rs`) builds the placement before
  `TierPlan::with_device` and prints both the plan line and the set line. The
  plan restates `placement.gpu_bytes(&index)`, not the all-or-nothing figure, so
  it never promises device bytes the backend does not keep.

## Correctness (measured)

Reported per command, because the placement tests are `#![cfg(feature =
"gguf")]` integration tests and the plain command runs none of them:

- `cargo test --locked`: 368 passed, 0 failed, 1 ignored (the live-lane row);
  0 of the placement tests run here.
- `cargo test --locked --all-features`: 635 passed, 0 failed, 138 ignored (live
  lane, device and artifact rows); this is the command that runs the placement
  cases: `tests/placement_streaming.rs` (3), `tests/placement_streaming_guards.rs`
  (5) and `tests/placement_plan_bytes.rs` (5).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- `cargo fmt --all -- --check`: PASS.
- Source gate, run start and handoff on this session's clone:
  `PASS nvdriver master 1586a2c6bad886c44170853f32df12f25a873ed8 advanced from 84777060e7cf974a6365f93f3c98ab5d0ee76c0c`
  (exit 0). Upstream advanced once during this fix (the `gp104_pmu_init`
  validation commit), so the clone was refreshed, the new identity recorded and
  the handoff verified against it; no finding in this record reads the nvdriver
  tree.

`tests/placement_streaming.rs` (3 tests) and
`tests/placement_streaming_guards.rs` (5 tests), both `--all-features`, over the
fixture shared at `tests/support/placement_fixture.rs`:

- `the_smallest_retainable_tensors_stream_with_bit_identical_rows`: the fixture
  stores `ssm_alpha`/`ssm_beta` as Q6_K, as the shipped graph requires, and the
  placement varies only their tier (the other three Q6_K matrices stay on the
  device). Both are 26,880 B each and are the smallest retainable tensors, so
  this is the placement a binding budget produces first. Four positions over
  non-zero state produce rows equal bit for bit to the all-device arm.
- `streamed_rows_equal_the_all_device_path_exactly`: the same synthetic layer
  with the widest matrix streamed; the streamed row equals the all-device row
  for four positions over non-zero state.
- `streamed_reads_are_counted_and_the_plan_reports_the_admitted_set`: the
  streamed run reads at least one extra pass of the streamed matrix
  (10,321,920 B) from the tiered source than the all-device run, the reads miss
  the RAM tier, the resident figure stays at most a thousandth of the streamed
  table while more than a full pass of it was served, and the plan and set lines
  report the admitted set (`device_tensors=4`, the admitted byte sum).
- `a_streamed_tensor_that_would_change_rows_is_refused_by_name`: a backend that
  keeps packed Q6_K but has no streaming Q6_K x Q8_K kernel serves the
  all-device set, and the same backend refuses a set that streams a Q6_K tensor,
  naming the tensor and the row change. This is the safety net for the mixer
  projections: a streamed path that cannot match the retained path is refused,
  never silently different.
- `a_streamed_tied_head_that_would_change_rows_is_refused_by_name`: the same net
  one operator over. `PreparedLmHead::bind_placed` consults the set for
  `token_embd.weight`, and the same retain-but-no-stream backend that serves the
  device placement is refused when the set places the head on `Ssd`, naming
  `token_embd.weight` and the row change; a backend that streams the packed rows
  under the retained kernel binds the same host-tier placement. The index is
  header-only, so the case names the 417,177,600 B matrix without building it.
  [measured] with the new refusal disabled (`if false && …`) the case fails, so
  it observes the condition it guards; the mutant was reverted and the case
  re-passed.
- `a_backend_that_retains_nothing_places_every_tensor_on_the_host_tier`: the
  derivation for a non-retaining backend places every retainable tensor on RAM
  (`device_tensors=0`, `streamed_bytes` equal to the whole retainable set) and
  the CPU reference backend prepares and steps the model under it, so the lane
  streams the file instead of failing every projection as "not placed by the
  declared set".
- `a_device_budget_admits_the_widest_tensors_and_streams_the_rest`: a budget
  holding only the widest tensor admits exactly it; a budget below every tensor
  streams all of them; the unbudgeted fill admits the whole retainable list; an
  MTP name the set does not place answers `None` and is refused by name.
- `a_budget_overrun_and_an_unplaced_tensor_are_refused_by_name`: a declaration
  wider than its budget is refused as `OverBudget` naming the `gpu` tier and the
  widest tensor, the same declaration inside the budget is accepted, and a
  prepared mixer refuses a tensor the set does not place by name.

`tests/placement_plan_bytes.rs` (5 tests, `--all-features`): the pinned-table
case asserts the placement's admitted set (`gpu_bytes = 1 543 234 560`
unbudgeted, the same aggregate as before), that a non-retaining backend places
the whole retainable set on RAM with zero device bytes, and a 512 MiB budget
case that admits a widest-first prefix and streams the rest; the F32/MTP names
are asserted outside the set. The segment refusal cases are unchanged.

## Streaming arithmetic (measured)

- The streamed arm and the retained arm run the same kernel for a packed Q6_K
  weight tile: `ProjectionWeights::FileBacked` reads packed rows and calls
  `Backend::matvec_q6k_q8k`, and `ProjectionWeights::Packed` reduces the
  retained rows through the backend's prepared handle, which is the same
  `matvec_q6k_q8k` kernel (`gguf.rs`, the kernel quantizes the activation block
  internally). The earlier per-suffix `q8_activations` flag selected the kernel
  by tier — F32 decode for a streamed `ssm_alpha`/`ssm_beta`, Q6_K x Q8_K for a
  retained one — and is removed, so the tier no longer selects the arithmetic
  for any tensor. The F32 decode path remains only for a genuinely F32 weight,
  which no placement can put on the device and which therefore streams in both
  arms [measured: the two new row-parity tests above, `--all-features`].
- A backend that keeps packed Q6_K but cannot stream it under that kernel makes
  the placement refuse the tensor by name at prepare time, before the first
  weight byte of that tensor, instead of substituting an F32 decode. Earlier
  projections of the same layer may already have read their own bytes; the
  guarantee is per tensor, not per run [measured: the refusal cases above].
- The tied head carries the same net at bind time: `PreparedLmHead::bind_placed`
  refuses a `token_embd.weight` placed on a streamed tier by such a backend,
  naming the tensor and the row change, before it reads a byte of the matrix
  [measured: `a_streamed_tied_head_that_would_change_rows_is_refused_by_name`].

## Review outcome

The independent review of `0e20430` recorded FAIL on the placement defect above
(`reviews/pt0046-placement.md`). The blocking finding is fixed in the commit
that carries this record: the two arms now share one kernel, the fixture stores
the two recurrent projections Q6_K so the parity test exercises the case, the
safety-net refusal is named and tested, the non-retaining placement is all-RAM,
and the vacuous promotion assertion is replaced by a resident-bytes-versus-table
comparison.

The re-review at `211d288` closed those findings and recorded a blocking size
gate plus two smaller items. The follow-up commit closes them:

- **Size gate [measured].** The 723-line `tests/placement_streaming.rs` is split
  by the cases it already separated: `tests/placement_streaming.rs` (198 lines,
  exactness and tier attribution) and `tests/placement_streaming_guards.rs` (233
  lines, refusal, non-retaining backend and budget), sharing the fixture in
  `tests/support/placement_fixture.rs` (388 lines, over the 300-line soft limit
  as a support module and well under the 500 hard limit). Every test name and
  assertion is kept. The two source files carry debt older than this partition,
  so each keeps a reasoned override in `.guardrails/scope.json`:
  `src/packed_decoder.rs` hard 700 (pre-existing 621-line decoder, cap
  reconciled for the ~50 lines this window added) and `src/packed_operators.rs`
  hard 1150 (existing entry, reconciled from 1000 for the ~70 lines this window
  added); both name the follow-up split. `python3 -B
  .devgate/scripts/regression_check.py --all` reports `0 over hard limit` and no
  over-hard ERROR for either source file or either test file; the two ERROR lines
  the suite still prints are the pre-existing `crates/` and `docs/` scope gaps.
- **Tied-head refusal.** The row-change refusal now covers
  `token_embd.weight` as well as the mixer projections, tested above.
- **Timing wording.** The refusal is before the first weight byte of the refused
  tensor, not of the run.

## Negative and remaining results

- The tied head's rows are not compared under the two placements in this
  record: the vocabulary matrix is 417,177,600 B and no synthetic artifact of
  that size is built in a unit test. Its placement decision and its row-change
  refusal are covered; only the row comparison is not. The all-device head
  comparison needs the pinned artifact. NOT_RUN; blocker: an artifact-sized
  fixture or the laptop's pinned Qwen3.8 2B pack; owner: the partition that
  closes the remaining placement parity.
- A bounded device budget has not been measured on the device: the CUDA cell
  would have to serve under `RUSTILIO_DEVICE_WEIGHTS_BYTES` and report VRAM.
  NOT_RUN; blocker: the device window and a CUDA build on the approved machine;
  owner: the P5 sequencing owner. No device, driver or qualification claim is
  made here.
- Streaming a fill larger than the RAM budget is served without demotion in the
  new test's counters, so the SSD arm of this scenario is the cache's own
  behaviour proven in `tests/residency_cache.rs`, not a new placement test.
- A single-position attention step still supplies no source
  (`AttentionSession::step`), so an attention projection outside the device set
  fails there by design; the prefill paths and `GatedDeltaSession::step_with`
  carry the source. The constraint is documented on the entry point rather than
  widened in this slice.
- No plan bytes are claimed for the MTP block or the F32 norm tensors: they are
  outside the placement set, so the loader refuses those names instead of
  inventing a tier, and the plan's per-tensor accounting covers the retainable
  set only.

## Merge with origin/main (2026-12-31)

The PT-0046 branch was merged with `origin/main` at `4ff41bac5dffb76a60fb6282a24813643a45d8b0`
(PT-0048 per-request cache attribution) before landing, as the handoff rule
requires; the merge is a merge commit, never a rebase or a force. The merge ran
with no textual conflicts.

- `src/local_chat_api/qwen35.rs` took both regions unchanged: main's
  `report_residency` now prints the cumulative row and then
  `served::report_request_cache(&stats.since(&before.cache), "-")`, and this
  branch's plan region declares `device_placement` from the header index,
  prints `TierPlan::for_run(..).with_device(placement.gpu_bytes(&index), ..)`,
  prints `placement.line(&index)` and calls `prepare_with_placement`. The two
  regions are disjoint in the file (served row ~116–129, plan ~262–319), so no
  hand resolution was needed; the placement code compiles against main's
  `CacheStats`, which now carries `read_ahead_bytes` and `request_line`.
- Exactly one `report_request_cache` definition survives in `served.rs` (plus
  its own unit-test call), and one call site in `qwen35.rs`, so a request prints
  the cumulative residency row, the request cache row and the served row once
  each — no cache row is printed twice.
- `.guardrails/scope.json` merged with this lane's two entries intact
  (`src/packed_decoder.rs` hard 700, `src/packed_operators.rs` hard 1150); main
  did not touch the file, so `tests/gguf.rs` (hard 2500) is unchanged here and
  the separate PT-0047 bump does not appear in this merge.
- `README.md` keeps main's `v0.1.0-alpha.77` record untouched beside this
  branch's dated placement status line.
- `src/residency/cache.rs`, `stats.rs` and their tests merged textually clean;
  this branch's `placement.rs`, `plan.rs` and `mod.rs` changes are unaffected.

Re-gated in the merged tree: `cargo fmt --all -- --check`, `cargo test --locked`
(375 passed), `cargo test --locked --all-features` (644 passed, 0 failed, which
now includes PT-0048's `tests/cache_attribution.rs`), Clippy `-D warnings`,
`gen-checksums.py verify` and `regression_check.py --all` (0 over hard limit).
The row formats are unchanged by the merge: the plan row stays
`placement-set: device_tensors=N device_bytes=N streamed_tensors=N
streamed_bytes=N` beside the tier plan, and the request row is main's
`residency-request: scope=request ... window_bytes=N read_ahead_bytes=N`.

## Second merge and the release-gate fix (2026-12-31)

[measured] The branch was merged again with `origin/main` at
`7590d56a9e2b0963be9039fbc0f9bc4294b3fead` (PT-0048's cache attribution,
PT-0047's tiered cache and the `v0.1.0-alpha.78` record) as the handoff rule
requires; the merge commit is `600b4a0`. `README.md` was the only textual
conflict and keeps both lanes' dated status lines beside main's alpha.78 block.
`src/local_chat_api/qwen35.rs` auto-merged with this branch's plan/prepare
placement region and main's `report_residency` intact, `served.rs` takes main's
`report_request_cache(now, before, req)` and `CacheStats::request_line`, and
`.guardrails/scope.json` keeps every pre-existing override including
`tests/gguf.rs` 2600, `src/packed_decoder.rs` 700 and `src/packed_operators.rs`
1150. This is a merge of the mandated flow, not a placement behaviour change.

[measured] The re-review of this branch then exposed a gate defect rather than a
placement defect. `scripts/check-release.py`'s `audit_releases` accepted a tag
only when its commit appeared in `git rev-list --first-parent HEAD`, yet the
handoff rule mandates merging `origin/main` into a work branch before landing
and `finish-work.sh` fast-forwards `main` to that branch tip: the main-side tag
(`v0.1.0-alpha.77` at `4ff41bac5dffb76a60fb6282a24813643a45d8b0`) becomes a
merge's second parent, so the gate raised "alpha tag ... is not on the
first-parent line after the base" and no future commit could clear it without
moving a tag or rewriting history, both forbidden. Root cause: the gate encoded
a rule stricter than the release contract, which is a reviewed point on the
main line's ancestry. Fix at `5409fb3`: a tag is valid when its commit is an
ancestor of `HEAD`, its window is measured where it arrives on the line, and the
ordering check is the topological one (each tag's commit a strict descendant of
the previous tag's commit). Numbering contiguity, duplicate refusal, README
block validation and the Changed-text comparison are unchanged.
[measured] With the strict rule restored,
`ReleaseGateTopologyTests.test_merge_brought_release_is_accepted` fails with the
reported message and passes with the fix; `tests/test_release.py` runs 41 tests
OK and the prevention gate runs its rows with matching named tests.
[inspected] The resolved registry row is `FAIL-RELEASE-MERGED-TAG`, appended
after the fix had a commit SHA and carried by its own commit.
