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
  figure and the placement cannot disagree.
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
  leaves it to the existing streaming logits path. `bind_resident` derives the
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

- `cargo test --locked`: 368 passed, 0 failed, 1 ignored (the live-lane row).
- `cargo test --locked --all-features`: 631 passed, 0 failed, 138 ignored (live
  lane, device and artifact rows).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- `cargo fmt --all -- --check`: PASS.
- `tests/placement_streaming.rs` (new, 4 tests):
  - `streamed_rows_equal_the_all_device_path_exactly`: one synthetic packed
    `qwen35` gated-delta layer with real bodies, prepared twice under a
    retaining backend — once with every Q6_K matrix on the device and once with
    the widest matrix streamed — produces bit-identical rows for four
    positions, over non-zero state.
  - `streamed_reads_are_counted_and_the_plan_reports_the_admitted_set`: the
    streamed run reads at least one extra pass of the streamed matrix
    (10,321,920 B) from the tiered source than the all-device run, the reads
    miss the RAM tier, no streamed table is promoted whole, and the plan and set
    lines report the admitted set (`device_tensors=2`, the admitted byte sum).
  - `a_device_budget_admits_the_widest_tensors_and_streams_the_rest`: a budget
    holding only the widest tensor admits exactly it; a budget below every
    tensor streams all of them; the unbudgeted fill admits the whole retainable
    list; an MTP name the set does not place answers `None` and is refused by
    name.
  - `a_budget_overrun_and_an_unplaced_tensor_are_refused_by_name`: a declaration
    wider than its budget is refused as `OverBudget` naming the `gpu` tier and
    the widest tensor, the same declaration inside the budget is accepted, and a
    prepared mixer refuses a tensor the set does not place by name.
- `tests/placement_plan_bytes.rs`: the pinned-table case now asserts the
  placement's admitted set (`gpu_bytes = 1 543 234 560` unbudgeted, the same
  aggregate as before) and a 512 MiB budget case that admits a widest-first
  prefix and streams the rest; the F32/MTP names are asserted outside the set.
  The segment refusal cases are unchanged.

## Negative and remaining results

- The recurrent `ssm_alpha`/`ssm_beta` projections keep `q8_activations = false`
  (llama.cpp raises them to F32), so a streamed copy of one of them computes
  through the FP32 decode path while a retained copy computes Q6_K x Q8_K. The
  two are therefore not bit-identical: a budget that streams those two changes
  their rows relative to the all-device path [inspected:
  `src/packed_operators.rs`, the `q8_activations` predicate and the two arms of
  `apply`]. The parity test therefore keeps them streamed in both arms and
  exercises parity on the Q8_K-eligible matrices. The fix — one activation
  precision for both arms, or keeping those two tensors device-side by rule —
  is not made here and needs its own row and owner.
- The tied head's rows are not compared under the two placements in this
  record: the vocabulary matrix is 417,177,600 B and no synthetic artifact of
  that size is built in a unit test. Only its placement decision is covered.
  The all-device head comparison needs the pinned artifact. NOT_RUN; blocker:
  an artifact-sized fixture or the laptop's pinned Qwen3.8 2B pack; owner: the
  partition that closes the remaining placement parity.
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
