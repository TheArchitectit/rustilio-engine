# PT-0046 / SL-0045 review — per-tensor placement feeds the RAM and SSD tiers

Reviewed SHA: `0e204306dba6e4e7b1dc55705e8c4ebe903abf60` ("Place weights per
tensor from a declared device set"), diff base `2fa2f2f6efa382ed448f27ffe9a5024a5aae7898`
("Register the cache partitions"). Branch
`work/2026-12-31-pt-0046-206618e2c465`. Reviewer: independent (did not write
this work). Requirement `product-efficiency-15`, tasks 10.1–10.4.

## Verdict: FAIL

One blocking defect: **a declared budget streams `ssm_alpha`/`ssm_beta`, and
streaming either of them changes its output rows.** The requirement says the
opposite in two places, and the loader neither pins those tensors nor refuses
the placement. The writer recorded the arithmetic fact correctly in the evidence
and then did not make the loader honour the requirement.

The evidence's own sentence is the finding:

> a streamed copy of one of them computes through the FP32 decode path while a
> retained copy computes Q6_K x Q8_K. The two are therefore not bit-identical: a
> budget that streams those two changes their rows relative to the all-device
> path

That is scenario 2 failing for two tensors in the product artifact, silently.

Labels: **[inspected]** quoted source at this SHA · **[measured]** a command and
its output, run in this checkout · **[arithmetic]** computed from quoted figures.
No device, CUDA, model or qualification run was performed by this review.

## Gates at this SHA

```
$ NVDRIVER_SOURCE=<per-session clone> python3 -B scripts/check-nvdriver.py
PASS nvdriver master 226500de74d71e7e3085bc46fce90f87ea554241 up to date   (exit 0)
$ cargo fmt --all -- --check                       exit 0
$ cargo test --locked                              368 passed, 0 failed, 1 ignored
$ cargo test --locked --all-features               631 passed, 0 failed, 138 ignored
$ cargo clippy --locked --all-targets --all-features -- -D warnings   exit 0
```

All four reproduce the writer's recorded figures. Two build-environment notes,
neither a property of this commit: the host disk was full, so the test target
lived outside the review worktree, and the `--all-features` build needed
`CARGO_PROFILE_TEST_DEBUG=0` to link inside the space available; test selection
and counts are unaffected by `-C debuginfo`.

### Source gate

Run start, and again for the handoff after upstream advanced during the review:

```
PASS nvdriver master 226500de74d71e7e3085bc46fce90f87ea554241 up to date
PASS nvdriver master a602c3e260f0472496f3d21a109fd19ff0c106e3 matches expected a602c3e260f0472496f3d21a109fd19ff0c106e3
```

The first `--expect …226500d…` verify failed on drift (upstream moved to
`a602c3e`), so the clone was refreshed, the new identity recorded, and the
review re-verified before this note was written. The reviewed commit is
unchanged at `0e204306dba6e4e7b1dc55705e8c4ebe903abf60`; every finding above
cites this worktree, not the nvdriver tree.

## Why F1 blocks rather than being recorded work

`spec.md:236` is a SHALL, and it is not satisfied by a caveat in the evidence:

> The loader SHALL place each tensor by a declared per-tensor placement set
> derived from a device budget, SHALL stream every other tensor through the
> tiered source, and SHALL preserve the exact output rows of the all-device
> path. Placement SHALL NOT change arithmetic or silently substitute a
> precision or layout.

and `spec.md:242-244` restates it as the scenario under review. Streaming these
two tensors substitutes the activation arithmetic (Q8_K-quantized versus exact
F32), which is the change of arithmetic the requirement forbids.

The placement is not merely able to stream them; **under any binding budget it
streams them first.** The fill is widest first (`placement.rs:109-131`), so the
smallest candidates are the first to fall out of the budget, and these two are
the smallest retainable tensors: `2048 × 16` elements is `26,880 B` each
(`128 × 210`) versus `10,321,920 B` for `blk.N.attn_qkv.weight` **[arithmetic]**
from the pinned table (`tests/placement_plan_bytes.rs:128-129`, `[2048, 16]`
Q6_K, and the streamed-matrix figure the streaming test asserts at
`tests/placement_streaming.rs:405`). A budget that binds
at all therefore produces a model whose `alpha`/`beta` projections are computed
one way and, unbudgeted, another way. That is the default product behaviour
under the new override, not an edge case.

The refusal option the requirement allows is not implemented either:
`ProjectionStorage::Placed` sends every declared non-`Gpu` tier to
`ProjectionWeights::FileBacked` with no further test (`packed_operators.rs:202`),
so there is no named error for a row-changing tensor. Silent, as charged.

## Findings, by severity

### F1 — blocking — a budget silently changes the rows of two tensors

**[inspected]** `packed_operators.rs:214` sets
`q8_activations: !matches!(suffix, "ssm_alpha.weight" | "ssm_beta.weight")`. The
retained arm is `ProjectionWeights::Packed` → `handle.apply` → the packed Q6_K
kernel (`249-253`); the streamed arm takes `packed_q6k = self.q8_activations &&
…` (`258`, `349`) which is false for these two, so it decodes to F32 and calls
`decoded.matvec` (`283-293`). `matvec_q6k_q8k` quantizes the activation block
before the dot product (`crates/rustilio-gguf/src/gguf.rs:270-275`), so the two
arms do different arithmetic on the same weights. The real artifact requires
`DType::Q6K` for both (`src/graph_state/executors/qwen35.rs:650-666`), so they
are inside `retainable_weights` (`packed_decoder.rs:368-385`) and are placeable
on either tier. I did not measure the magnitude of the divergence, only that the
kernels differ and the code selects them by tier.

Required fix, either arm of the requirement:

- pin both names to `Tier::Gpu` in `device_placement` regardless of budget, so
  the admitted set is `retainable_weights` minus a pinned set and the fill runs
  widest first over the rest (the plan then counts the pinned bytes, which
  `plan.rs` already does because it restates `placement.gpu_bytes`); or
- have `ProjectionStorage::Placed` refuse a `Ram`/`Ssd` tensor whose
  `q8_activations` is false, with a named error that says which tensor and which
  tier, and make the plan reject such a set before the first weight byte.

Add the test that proves the chosen arm: a Q6_K `ssm_alpha`/`ssm_beta` fixture
where the all-device and reduced arms both run, asserting either identical rows
(pin) or the named refusal (stream). The fixture in F2 cannot express this case
as written.

### F2 — major — the parity test avoids the only case that is not at parity

**[inspected]** `tests/placement_streaming.rs:313-333`: `full_set()` places the
three Q6_K matrices on `Gpu` and **both `ssm_alpha` and `ssm_beta` on `Ram`**;
`partial_set()` moves one matrix to `Ram`. So "the all-device path" in
`streamed_rows_equal_the_all_device_path_exactly` streams those two tensors in
both arms, and the comparison cannot observe their row change. The fixture also
stores them as F32 (`177-184`, "a placement may not put a non-Q6_K tensor on the
device, so they stream"), while the shipped graph requires Q6_K — the fixture
differs from the product on exactly the dimension under test.

The measurement it does make is real and passes: same-kernel Q6_K parity over
four positions on non-zero state, `[measured]` in this checkout. Its name and
the README sentence drawn from it overstate the scope. Rename to what it proves
(Q6_K-eligible matrices) and keep the two flagged tensors separate until F1 is
fixed.

### F3 — major — the README states the parity result unqualified

**[inspected]** `README.md` (2026-12-31 placement entry): "On a synthetic packed
layer the streamed rows are exactly the all-device rows". Under a binding budget
that is false for two tensors, as the evidence record itself says. The line must
carry the qualifier the evidence carries, or F1 must land first. This is the
"negative result not buried" rule applied to the README, which is where a reader
meets the claim first. The neighbouring dated lines are unlabelled prose, so the
missing `[measured]` label is consistent with house style and is not itself the
defect; the unqualified claim is.

### F4 — major — an empty set makes a non-retaining backend unloadable, unnamed

**[inspected]** `packed_decoder.rs:387-397`: `device_placement` returns
`PlacementSet::empty()` when `prepares_packed_q6k()` is false, and every
projection then fails `tier_required` → `PlacementError::Unknown` → "tensor
blk.0.attn_qkv.weight is not placed by the declared set"
(`packed_operators.rs:162`). Before this commit `ProjectionStorage::PackedOrFile`
streamed the whole artifact in that case. `Cpu` inherits the trait default
`false` (`crates/rustilio-base/src/lib.rs:111`), so the CPU reference lane can no
longer prepare a file-backed model at all, with a message that names the wrong
cause. No running test covers it: `tests/tiered_prepare.rs:53` and the oracle
rows are ignored live-lane rows (`[measured]`: `1 ignored, 0 ran` under
`--features qwen-tokenizer`). Not a product regression — CUDA retains, and the
CPU path is test-phase only — but it is an undocumented behaviour change whose
error misattributes the fault. Refuse with a named backend error ("the backend
cannot retain packed Q6_K, so the placement set is empty") and record it, or
keep an all-stream fallback.

### F5 — medium — "no whole-table promotion" rests on a vacuous assertion

**[inspected]** `tests/placement_streaming.rs:415-418` asserts
`tiered.used_bytes <= tiered.budget_bytes`. `used_bytes` is bounded by the cache
budget by construction (`cache.rs:27-37`, eviction), so the assertion cannot
fail and proves nothing about promotion. The genuine counter evidence around it
is sound: `streamed_bytes >= device_bytes + streamed_matrix` over two positions
and `misses > 0` do attribute the streamed traffic to the source
(`[measured]`, passes). Compare `used_bytes` against the streamed table instead
(it must stay far below it), and drop the claim the assertion does not support.
The SSD arm is not exercised by any placement test — the evidence says so
honestly; scenario 3's "RAM and SSD counters" is therefore half-covered.

### F6 — minor — the evidence attributes the new tests to the wrong command

**[measured]** the counts themselves reproduce exactly: `cargo test --locked`
368 passed, 0 failed, 1 ignored; `cargo test --locked --all-features` 631
passed, 0 failed, 138 ignored; `cargo fmt --all -- --check` clean;
`cargo clippy --locked --all-targets --all-features -- -D warnings` clean.

But the plain command executes **0** of the new placement tests: both files are
`#![cfg(feature = "gguf")]` (`tests/placement_streaming.rs:12`,
`tests/placement_plan_bytes.rs:7`), and the 4 + 4 tests run only under a
features build (**[measured]**: 4 + 4 passed with `--features gguf`). The
evidence lists the 4 streaming tests as a sub-bullet of the plain count, where
they did not run. The placement coverage is real; the attribution is what needs
fixing — report the count per command, as the evidence does elsewhere.

### F7 — minor

- `GatedDeltaSession::step` still carries no doc comment, while its sibling
  `AttentionSession::step` gained one explaining the `source: None` refusal
  (`packed_operators.rs:596-603`, `923-930`). `step_with`'s doc cross-references
  it, so the path is documented somewhere; make the two entry points consistent.
- `check_device_budget` has no production caller (`[measured]`: only the two
  test files). The budget is enforced by construction in `admit_within`, so
  nothing is wrong, but the tier-naming overrun refusal in scenario 4 is an API
  contract only.

## What passes

- **Placement arithmetic (scenario 1).** Widest first with the name tie-break,
  stop at the first tensor that does not fit, prefix property holds
  (`placement.rs:109-131`); `tier_required` fails closed on an unknown name
  (`52-62`); the pinned-table budget case admits a widest-first prefix and
  streams the rest with `smallest_admitted >= largest_streamed`
  (`tests/placement_plan_bytes.rs:182-227`, `[measured]`).
- **Plan bytes.** `local_chat_api/qwen35.rs:271-289` restates
  `placement.gpu_bytes(&index)` into `TierPlan::with_device`, and the doc
  contract in `residency/plan.rs:50-57` states that the caller passes the
  admitted sum. The plan therefore cannot promise device bytes the backend does
  not keep. `device_weights_bytes` is now the sum of the same list
  (`packed_decoder.rs:347-363`), so the aggregate and the set cannot disagree.
- **Refusals (scenario 4).** Unplaced tensor refused by name, overrun refused as
  `OverBudget` naming `gpu` and the widest tensor, in-budget set accepted
  (`tests/placement_streaming.rs:481-537`, `[measured]`). A non-Q6_K tensor
  declared on the device is refused rather than silently dequantized
  (`packed_operators.rs:167-171`).
- **Traps.** No `unsafe` in any changed file `[measured]`. Sizes: `placement.rs`
  212, `placement_streaming.rs` 555, `placement_plan_bytes.rs` 354 — inside the
  src <500 and tests <600 gates. `// spec: product-efficiency-15` on the new
  module and both test files; `residency/mod.rs` binding extended;
  `residency/placement.rs` holds no model facts, and the one model fact the
  derivation needs lives in the `packed_decoder` adapter.
- **Records.** Evidence rows carry `[measured]`/`[inspected]` labels, the three
  NOT_RUN rows name a blocker and an owner, no hostname, username or personal
  path appears, and no device or qualification claim is made. The
  `alpha`/`beta` caveat and the uncompared tied head are in "Negative and
  remaining results" rather than buried. Spec closure row stays
  `PARTIAL` / `NOT_RUN until PT-0046's evidence is reviewed`, which is correct
  while this review is open. Tasks 10.1–10.4 are unticked `[measured]`.

## Required before PASS

1. F1: pin the two tensors to the device tier, or refuse to stream them by
   name; with the test that proves it on a Q6_K fixture.
2. F2: make the parity test cover the tensors whose parity is in question, or
   name its reduced scope honestly.
3. F3: qualify the README claim.
4. F4: name the empty-set refusal, and record the behaviour change.
5. F5: replace the vacuous promotion assertion with one that can fail.
6. F6: report the test counts per command.

No code, test or record was modified by this review; this note is left
uncommitted.

# Re-review at `211d288e66a735e085e2404d406644770ea33a86`

Second round. Reviewed SHA `211d288e66a735e085e2404d406644770ea33a86` ("Stream
Q6_K tensors through the retained arm's kernel"), first-parent of the reviewed
round `0e204306dba6e4e7b1dc55705e8c4ebe903abf60`. Branch
`work/2026-12-31-pt-0046-206618e2c465`. Same independent reviewer as round 1;
no writer context. Requirement `product-efficiency-15`, tasks 10.1–10.4.

## Verdict: FAIL

**F1 is genuinely closed**, and so are F2–F6: every finding of round 1 now
holds a measurement that would fail if the defect returned. The blocking item
is new to this round's own measurement scope and is a **gate**, not the kernel:

- **S1 — blocking — the per-file size gate reports three touched files over
  their hard limits**, one of them this partition's own new test at
  `723 / 500`. Round 1 under-measured this (it compared the test file against
  the framework's 600-line *test* limit; this repository's `tests/*.rs` files
  are sized against the 500-line source limit — `[measured]` below). The
  defect is a split, not a redesign; no kernel, plan or record claim changes.

Nothing in F1–F6 regressed. Rejecting on size is the same class of round-1
item the PT-0012 window was rejected for ("six source files over the 500-line
hard limit").

Labels: **[inspected]** quoted source at this SHA · **[measured]** a command and
its output, run in this checkout · **[arithmetic]** computed from quoted
figures. No device, CUDA, model, driver or qualification run was performed.

## Source gate at this review

Run start, and again at handoff after upstream advanced during the work:

```
PASS nvdriver master a602c3e260f0472496f3d21a109fd19ff0c106e3 up to date
PASS nvdriver master 84777060e7cf974a6365f93f3c98ab5d0ee76c0c advanced from a602c3e260f0472496f3d21a109fd19ff0c106e3
```

The `--expect a602c3e…` verify failed on drift (upstream moved to `8477706`), so
the clone was refreshed and the new identity recorded before this note was
written. The reviewed commit is unchanged at `211d288`; no finding below reads
the nvdriver tree.

## Gates at this SHA [measured]

```
$ cargo fmt --all -- --check                                          exit 0
$ cargo test --locked                                                 368 passed, 0 failed, 1 ignored
$ cargo test --locked --all-features                                  634 passed, 0 failed, 138 ignored
$ cargo clippy --locked --all-targets --all-features -- -D warnings   exit 0
```

The evidence's per-command counts reproduce exactly: the placement tests run
only under `--all-features` (`tests/placement_streaming.rs` 7,
`tests/placement_plan_bytes.rs` 5), so F6 is closed. Registering the placement
tests moved the all-features total 631 → 634, which is the three added cases.

## F1 — closed, and the test that closes it can fail

**[inspected]** the per-suffix selector is gone: `Projection` has no
`q8_activations` field (`packed_operators.rs:123-132`), the string
`q8_activations` no longer appears in `src/`, and both streamed entry points
gate on the weight kind and the backend's kernel only —
`packed_q6k = span.kind() == Q6K && backend.supports_q6k_q8k()`
(`packed_operators.rs:275-276` in `apply`, `365-366` in `apply_batch`). The
retained arm is unchanged: `Tier::Gpu` reads packed rows and calls
`prepare_packed` (`166-198`), and `ProjectionWeights::Packed` reduces that
handle (`262-266`). For one Q6_K tile both arms now reach
`Backend::matvec_q6k_q8k`, and no suffix, label or flag remains that could
select different arithmetic for the same weight kind on a different tier. The
F32 decode branch is reachable only for a non-Q6_K span or a backend with no
Q6_K x Q8_K kernel, and the second case is the one S2 below refuses.

**[measured]** the new exactness test streams exactly the pair under review and
compares bit for bit:

- fixture dtypes: `ssm_alpha`/`ssm_beta` are built by `q6k(...)`
  (`tests/placement_streaming.rs:211-213`), the same constructor as the three
  matrices, and `[measured]` the test asserts both spans are `26 880 B`, equal
  to the smallest retainable figure over the whole candidate list;
- arms differ only in those two tensors' tier: `full_set()` places all five
  Q6_K tensors on `Gpu`, `smallest_streamed_set()` moves exactly
  `ssm_alpha`/`ssm_beta` to `Ram` (`tests/placement_streaming.rs:341-370`), and
  the test asserts `device_tensors = 3` against `5` [`measured`];
- four positions over non-zero state: the row comparison runs `0..4`, and
  `assert!(all_device.state().iter().any(|value| *value != 0.0))` guards the
  comparison against zeros [`measured`];
- `$ cargo test --all-features --test placement_streaming` → 7 passed, 0
  failed.

**Mutation check that the test can fail** [`measured`]. Because a parity test
that cannot observe the defect is exactly what F1/F2 charged, the round-1
behaviour was reintroduced in a throwaway copy of this SHA outside the
worktree (not in it): the shared predicate became
`… && self.rows != 16` in both `apply` and `apply_batch`, which puts the two
the two 16-row recurrent projections back on the F32 decode while every other tile
keeps the kernel. The new test failed at once:

```
the_smallest_retainable_tensors_stream_with_bit_identical_rows ... FAILED
assertion `left == right` failed: position 0: streaming ssm_alpha/ssm_beta changed the row
  left: [-30.743092, …]   right: [-30.752508, …]
```

The mutant tree and its target directory were deleted; this worktree was never
modified. So F1 is closed by a test with a demonstrated failure mode, not by
inspection alone.

## Refusal safety net — fires for the real condition, silent on the tied head

**[inspected]** `packed_operators.rs:207-218` refuses a Q6_K span on
`Ram`/`Ssd` when the backend both keeps packed Q6_K and cannot stream it, naming
the tensor, its tier and the row change. `[measured]`
`a_streamed_tensor_that_would_change_rows_is_refused_by_name` passes: the same
backend serves the all-device set and refuses the set that streams one Q6_K
tensor, and the message contains the tensor name and `rows`.

**[inspected]** it cannot fire on any shipped configuration: `Cuda` answers
`prepares_packed_q6k() = retains_packed_q6k()` and `supports_q6k_q8k() = true`
unconditionally (`crates/rustilio-cuda/src/cuda.rs:689-697`), `Cpu` inherits
`false` for the first (`crates/rustilio-base/src/lib.rs:111`), and the fixture
backend answers `true` for the second
(`crates/rustilio-fixtures/src/lib.rs:46`). The conjunction therefore needs a
backend that retains but cannot stream, which none is.

**S2 — major, not blocking — the net covers `Projection` only.** The tied head
has the same shape of gate and no refusal:
`PreparedLmHead::bind_placed` falls through to the streaming logits path for
`Ram`/`Ssd` (`src/qwen35_head.rs:78-82`), and that path decodes to F32 when
`supports_q6k_q8k()` is false (`qwen35_head.rs:180-192`) while `retain` uses the
prepared Q6_K handle (`111-137`). A retain-but-no-stream backend with a budget
below the 417 MB head would stream the head through different arithmetic with
no refusal — the same defect F1 charged, one operator over. It is unreachable
on every shipped backend (as above), and the record honestly keeps head parity
NOT_RUN, so this is a coverage gap and an overstated sentence, not a silent
product defect: the evidence says "a streamed path that cannot match the
retained path is refused, never silently different"
(`evidence/pt0046-placement.md`, "Streaming arithmetic"), which is true of the
mixer projections and not yet of the head. Either extend the refusal to the head
or narrow that sentence.

## F2–F6, closed

- **F2** closed: the fixture stores the pair Q6_K as the shipped graph requires
  (`tests/placement_streaming.rs:211-213`), and the parity comparison runs on the
  tensors whose parity was in question, with the other three held on the device
  (§F1 above). The old test is kept and still passes; its scope is no longer the
  only parity evidence.
- **F3** closed: the README now states the mechanism before the result and names
  the pair — "A streamed tensor runs the same kernel a retained copy runs, so the
  tier never selects the arithmetic … including the recurrent
  `ssm_alpha`/`ssm_beta` pair" (`README.md:187-193`). One wording nit, not a
  finding: "for every tensor" reaches `attn_gate`/`ssm_out`, which no test
  streams; the mechanism covers them, the measurement does not name them.
- **F4** closed: `device_placement(index, false, …)` now derives a zero device
  budget and places the whole retainable set on `Ram`
  (`packed_decoder.rs:391-400`), so the CPU lane prepares and streams instead of
  failing every projection as unplaced. `[measured]`
  `a_backend_that_retains_nothing_places_every_tensor_on_the_host_tier` passes,
  including a real `Cpu` prepare and step, and
  `tests/placement_plan_bytes.rs:181-189` asserts the same derivation on the
  pinned table.
- **F5** closed: `tiered.used_bytes <= streamed_matrix / 1000` (10 321 B against
  a 10 321 920 B table) replaces the vacuous budget comparison
  (`tests/placement_streaming.rs:582-587`). It can fail — the resident window is
  4 MiB (`RangeCache::new(4096, 1024)`), so a promoted table would breach it —
  and the surrounding attribution (`streamed_bytes >= device_bytes +
  streamed_matrix`, `misses > 0`) still holds [`measured`]. The SSD arm is still
  not exercised by a placement test, and the record still says so.
- **F6** closed: counts reported per command, and they reproduce (§Gates).

## S1 — blocking — three touched files over the size gate

**[measured]** `python3 -B .devgate/scripts/regression_check.py --all` over this
checkout, FILE-SIZE CHECK section:

```
ERROR  src/packed_operators.rs      (1105 lines, limit 1000)  OVER HARD LIMIT
ERROR  tests/placement_streaming.rs ( 723 lines, limit  500)  OVER HARD LIMIT
ERROR  src/packed_decoder.rs        ( 671 lines, limit  500)  OVER HARD LIMIT
```

Line counts per SHA, same command shape [`measured`]:

| file | base `2fa2f2f` | round 1 `0e20430` | this SHA | hard limit |
| --- | --- | --- | --- | --- |
| `tests/placement_streaming.rs` | — | 555 | **723** | 500 |
| `src/packed_operators.rs` | 1031 | 1087 | **1105** | 1000 (reasoned override) |
| `src/packed_decoder.rs` | 621 | 665 | **671** | 500 |

Two notes for the record, both mine: the 500 figure for a `tests/*.rs` file is
what the framework reports (`regression_sizes._classify_file` judges this path
at the source hard limit), and round 1's "inside the tests < 600 gate" sentence
was wrong — the file was already 55 lines over at `0e20430`. The two source
files carry debt older than this partition (both were over at the base commit);
this partition's own addition is the new test file, and the fix commit grew it
by 168 further lines. The framework's suite still prints an overall
`gate-report: regression OK`, so the suite's aggregate is inconsistent with its
own per-file ERROR lines; the per-file line is the one that names the breach,
and a touched file over its hard limit is the documented blocking class.

Required: split `tests/placement_streaming.rs` along the cases it already
separates (parity / counters-and-plan / budget-and-refusals), which returns it
under 500; and either split or extend the reasoned `packed_operators` override
(the file is 105 over it) or record a new reason with the named follow-up — a
size exception is a record, not a silent pass. `packed_decoder.rs` needs its own
decision: 171 over with no override.

## S3 — minor

- The evidence and the commit message say the refusal happens "before the first
  weight byte" (`evidence/pt0046-placement.md`, "Streaming arithmetic"). It
  happens when the offending projection is prepared — before that tensor's
  bytes, after earlier projections have read theirs. Say which.
- Round 1's F7 is partly addressed: `GatedDeltaSession::step` now documents its
  missing source (`packed_operators.rs:614-617`). `check_device_budget` still
  has only test callers, still API-contract-only, still worth stating.

## What still passes at this SHA

- **Placement arithmetic.** Widest first with the name tie-break, prefix
  property, fail-closed `tier_required` on a name the set does not hold —
  unchanged and re-passing (`a_device_budget_admits_the_widest…`,
  `a_budget_overrun_and_an_unplaced_tensor_are_refused_by_name`) [`measured`].
- **Plan bytes.** `local_chat_api/qwen35.rs:270-288` still restates
  `placement.gpu_bytes(&index)` into `TierPlan::with_device`, so a bounded
  budget cannot promise device bytes the backend does not keep; the zero-budget
  derivation prints `device_tensors=0` honestly.
- **No `unsafe`** in any changed file [`measured`]; spec comments present on
  `src/residency/placement.rs:1` and both test files; `residency/mod.rs` binding
  unchanged; no model fact moved into the cross-model module.
- **Records.** Tasks 10.1–10.4 are still unticked (the auditor owns the ticks),
  the three NOT_RUN rows still carry a blocker and an owner, the spec closure row
  still reads `PARTIAL` / `NOT_RUN until PT-0046's evidence is reviewed`, and no
  hostname, username, serial or private path appears in the new text.

## Required before PASS at the next round

1. S1: bring the three touched files under their limits (split the new test
   file; split or re-reason `packed_operators.rs`; decide `packed_decoder.rs`).
2. S2: extend the row-change refusal to the tied head, or narrow the evidence
   sentence to the projections it covers.
3. S3: make the refusal timing sentence exact.

No code, test or record was modified by this review; this section is left
uncommitted beside the round-1 note.

# Final re-review at `9db98db2998b5b5c1668dd63decdad481cbacde1`

Third round, and the round the branch lands on. Reviewed SHA
`9db98db2998b5b5c1668dd63decdad481cbacde1` ("Merge origin/main into the PT-0046
branch"), whose first parent is `85f5bb6` (the actual merge of `origin/main`
`4ff41ba`), whose first parent is `287f9fc` ("Split the placement tests and
refuse a row-changing tied head"), whose first parent is `211d288` — the SHA
round 2 rejected. Branch `work/2026-12-31-pt-0046-206618e2c465`; diff base
`2fa2f2f` (`origin/main` before the merge), plus the merged `4ff41ba`. Same
independent reviewer as rounds 1–2; no writer context. Requirement
`product-efficiency-15`, tasks 10.1–10.4.

## Verdict: PASS

All three round-2 findings are closed by measurement at this SHA, nothing in
rounds 1–2 regressed, and the merge with `origin/main` (`v0.1.0-alpha.77` /
PT-0048) took main's side unchanged where the two lanes overlap. The size gate
reports **0 over hard limit**, the tied-head refusal fires with the named
message and its test fails when the refusal is disabled, and the four gates
reproduce the evidence's per-command counts exactly.

Labels: **[inspected]** quoted source at this SHA · **[measured]** a command and
its output, run in this checkout or in a throwaway copy outside it ·
**[arithmetic]** computed from quoted figures. No device, CUDA, model, driver or
qualification run was performed by this review, and no nvdriver claim is made:
this partition and this round touch no driver code.

## Gates at this SHA [measured]

Run in a target directory outside the worktree (`/var/tmp/wt-pt0046-review3-target`,
outputs under `/var/tmp/pt0046-review3-tmp`) because `/mnt/data` is near full:

```
$ cargo fmt --all -- --check                                          exit 0
$ cargo test --locked                        375 passed, 0 failed, 1 ignored   (110 test binaries)
$ cargo test --locked --all-features         644 passed, 0 failed, 138 ignored (110 test binaries)
$ cargo clippy --locked --all-targets --all-features -- -D warnings   exit 0
```

Both counts match the merge note's recorded `375` / `644` exactly. Per-command,
the placement suites run under `--all-features` only, as the evidence says:
`tests/placement_streaming.rs` 3, `tests/placement_streaming_guards.rs` 5,
`tests/placement_plan_bytes.rs` 5 — 13 passed, 0 failed. `--all-features` rose
634 → 644 from `211d288`: three added placement cases (the split's tied-head
case and PT-0048's `tests/cache_attribution.rs` on the merged side).

## S1 — closed: no touched file is over a hard limit

**[measured]** `python3 -B .devgate/scripts/regression_check.py --all` in this
checkout: exit 0, summary `0 over hard limit (blocks commit)`, and **zero**
lines matching `OVER HARD LIMIT`. The suite still prints exactly the two
pre-existing ERRORs — `crates/` and `docs/` `NOT IN SIZE-GATE SCOPE` — which are
overlay declarations, not file counts; this branch adds no file under either
root **[measured]**, and the overlay is untouched.

| file | base `2fa2f2f` | round 2 `211d288` | this SHA | limit now |
| --- | --- | --- | --- | --- |
| `tests/placement_streaming.rs` | — | 723 | **198** | 500 |
| `tests/placement_streaming_guards.rs` | — | — | **233** | 500 |
| `tests/support/placement_fixture.rs` | — | — | **388** | 500 (soft 300) |
| `src/packed_operators.rs` | 1031 | 1105 | **1105** | 1150 (override) |
| `src/packed_decoder.rs` | 621 | 671 | **671** | 700 (override) |

**The split kept every test and assertion [measured].** Comparing each test body
at `211d288` with its body in the two new files, all seven names are present with
identical assertion counts — `the_smallest_retainable…` 9, `streamed_rows_equal…`
3, `a_streamed_tensor_that_would_change_rows…` 2, `a_backend_that_retains_nothing…`
5, `streamed_reads_are_counted…` 8, `a_device_budget_admits_the_widest…` 10,
`a_budget_overrun_and_an_unplaced_tensor…` 4 — plus the one new tied-head case.
Fifteen fixture helpers moved to `tests/support/placement_fixture.rs` with
identical bodies; the single structural difference is `head_index` delegating to
the new `head_index_at` with the same `logical = (len + 2) << 20` derivation.
Nothing was dropped to make a count fit.

**The two overrides read truthfully and only raise the two source caps.** I
measured the additions against the base: `src/packed_operators.rs` +122/−48 =
**+74** net ("about 70 lines" in the reason), `src/packed_decoder.rs` +67/−17 =
**+50** net ("about 50 lines", from a 621-line base — both figures check), and
the diff really removes the per-suffix `q8_activations` selector, adds
`ProjectionStorage::Placed`, the named refusal and `retainable_weights` /
`device_placement`. Each entry names its follow-up split. The `.guardrails/scope.json`
diff at this SHA touches **only** those two keys: `tests/gguf.rs` stays 2500 and
the file itself is unchanged on this branch (`git diff 2fa2f2f HEAD -- tests/gguf.rs`
empty; the gate prints it as the pre-existing `2522 vs 2500` warning, not touched
by this diff), and `origin/main` did not touch the file between the base and the
merge **[measured]**. One honest note, not a finding: `1105 < 1150` and
`671 < 700` leave 45 and 29 lines of recorded headroom, which is the same shape
as the neighbours in the file (915 vs 950, 636 vs 650); the debt is named, not
hidden, and the file is no longer "105 over its limit".

## S2 — closed: the tied head refuses the same way, and the test can fail

**[inspected]** `src/qwen35_head.rs:72-102`: `bind_placed` matches the head's tier,
retains on `Gpu`, and on `Ram`/`Ssd` refuses when the span is Q6_K, the backend
*keeps* packed Q6_K and the backend *cannot* stream it — the same conjunction the
mixer projections use, one operator over. The error names `token_embd.weight`
and the row change:

> `token_embd.weight is placed on the ssd tier but the backend keeps packed Q6_K and cannot stream it through the retained arm's Q6_K x Q8_K kernel, so streaming it would change its rows`

The refusal precedes any read of the matrix: the `retain` path is the only arm
that touches the source, and a `Ram`/`Ssd` head never enters it. `bind_resident`
routes through the same function, so the derivation and the refusal cannot
diverge.

**[measured]** `a_streamed_tied_head_that_would_change_rows_is_refused_by_name`
passes: a header-only index names the whole 417,177,600 B matrix without building
it, the retain-but-no-stream backend is refused with the message above (the test
asserts both `token_embd.weight` and `rows`), and the same host-tier placement
binds on a backend that streams the packed rows. The test cannot pass vacuously —
its success arm is `Err`, and `Ok` panics with "a row-changing streamed tied head
was accepted".

**[measured] mutation check, reproduced.** In a throwaway clone of this SHA
outside the worktree the refusal condition was disabled (`if false && …` in
`bind_placed`) and the suite re-run:

```
$ cargo test --locked --all-features --test placement_streaming_guards
a_streamed_tied_head_that_would_change_rows_is_refused_by_name ... FAILED
a row-changing streamed tied head was accepted        (tests/placement_streaming_guards.rs:91)
test result: FAILED. 4 passed; 1 failed; 0 ignored
```

The other four guard cases stayed green, so the mutation is local to the refusal.
The clone and its target directory were deleted; this worktree was never
modified. The evidence's parallel claim for the same test is therefore accurate.

## S3 — closed: the timing sentence says what the code does

**[inspected]** `evidence/pt0046-placement.md`, "Streaming arithmetic": "the
placement refuse[s] the tensor by name at prepare time, **before the first weight
byte of that tensor**, instead of substituting an F32 decode. Earlier projections
of the same layer may already have read their own bytes; the guarantee is per
tensor, not per run", and for the head "before it reads a byte of the matrix".
Both match the code paths quoted above. The two surviving "before the first
weight byte" phrases elsewhere (`residency/plan.rs:53`,
`local_chat_api/qwen35.rs:263`) are about the *plan* being printed before any
weight byte, which is a different and correct statement.

## The merge with `origin/main` regressed nothing

`85f5bb6`/`9db98db` merged `4ff41ba` (PT-0048, `v0.1.0-alpha.77`); `9db98db`
itself adds only a 38-line evidence merge note **[measured]**.

- **PT-0048's side is byte-identical to main** **[measured]**: `src/residency/stats.rs`,
  `src/local_chat_api/served.rs`, `src/residency/cache.rs`,
  `tests/cache_attribution.rs` and the PT-0048 evidence record all diff empty
  against `4ff41ba`. `CacheStats::request_line` and `read_ahead_bytes` are intact
  and the request row still ends `window_bytes=… read_ahead_bytes=…`.
- **One cache row per request** **[measured]**: `report_request_cache` is defined
  once (`served.rs:211`) with one production call site (`qwen35.rs:128`); the
  only other mention is the helper's own unit test. `request_line` is called
  only from the helper's gate, so a request prints the cumulative row, the
  request row and the served row once each.
- **Placement's plan wiring survives** **[measured]**: `qwen35.rs:283-286` still
  feeds `placement.gpu_bytes(&index)` into `TierPlan::with_device` and prints
  `placement.line(&index)`; `streamed_reads_are_counted_and_the_plan_reports_the_admitted_set`
  passes at this SHA.
- **Records** **[measured]**: main's `## Latest alpha: v0.1.0-alpha.77` block is
  untouched (the branch's README diff is a single +15-line insertion at the
  placement status position), and both lanes keep their dated status lines
  (`README.md:127` the request cache delta, `README.md:194` the placement line).
- **Checksums** **[measured]**: `python3 -B .devgate/scripts/gen-checksums.py verify`
  → `VERIFY OK — 124 checksums match`.

One structural observation, not a finding: `scripts/check-release.py` fails at
this HEAD with "alpha tag v0.1.0-alpha.77 is not on the first-parent line after
the base". It fails identically at `211d288`, `85f5bb6` and `9db98db`
**[measured]**, because the tag exists on `origin/main` while a work branch's
first parent is its own line; it is a property of any `work/` branch carrying a
newer main-side tag, and the landing step restores first-parent lineage. It is
not caused by the merge and changes no claim above.

## What changed since `211d288`

1. **Split, no renames.** The 723-line placement test became `tests/placement_streaming.rs`
   (198, exactness and tier attribution) and `tests/placement_streaming_guards.rs`
   (233, refusal, non-retaining backend, budget) over a shared 388-line fixture.
   Every old name, body and assertion count survives (§S1).
2. **Caps reconciled, not waived.** `packed_operators.rs` 1000 → 1150 and a new
   `packed_decoder.rs` 700, each with a measured growth figure and the named
   follow-up split; no other entry moved.
3. **Tied-head refusal** added in `PreparedLmHead::bind_placed` with the named
   message and a test that fails when it is disabled (§S2).
4. **Timing wording** narrowed to the tensor and the head (§S3).
5. **Main merged** at `85f5bb6`, no textual conflicts, main's PT-0048 side taken
   unchanged (§above).

## What still stands from earlier rounds, re-checked

- **F1** closed and still proven: the tier never selects the arithmetic for a
  Q6_K weight; the bit-identical-row test streams exactly `ssm_alpha`/`ssm_beta`
  and passes **[measured]**.
- **F4** closed: a non-retaining backend derives a zero budget and places the
  retainable set on RAM; the CPU reference prepares and steps it.
- **F5** closed: resident bytes are compared against the streamed table
  (`/1000`), which a promoted table would breach.
- **Placement arithmetic and plan bytes** unchanged: widest first with the name
  tie-break, fail-closed `tier_required`, `gpu_bytes` restated into the plan.
- **Records.** The three NOT_RUN rows still name a blocker and an owner, the
  tied-head row comparison stays honestly NOT_RUN, the SSD placement arm stays
  unexercised by a placement test and the record says so, the spec closure row
  stays `PARTIAL` / `NOT_RUN until PT-0046's evidence is reviewed` (correct
  until the auditor ticks it), tasks 10.1–10.4 are still unticked, no `unsafe`
  in a changed file, and no hostname, username, serial or private path appears.

## Required before PASS at the next round

None. This section is the PASS and leaves the branch landable as reviewed at
`9db98db2998b5b5c1668dd63decdad481cbacde1`; the open items above are recorded
follow-ups (the named module splits, the tied-head row comparison, the device
budget measurement) with owners, not blockers.

No code, test or record was modified by this review; this section is left
uncommitted beside the round-1 and round-2 notes.
