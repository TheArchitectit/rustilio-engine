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
