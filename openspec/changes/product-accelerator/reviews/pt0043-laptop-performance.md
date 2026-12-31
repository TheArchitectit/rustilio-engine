# Independent review — PT-0043 served laptop performance loop

- **Reviewer:** independent session; no writer context and no part in the work.
- **Reviewed revision:** `4c7fef7a2b5f7bd5c673d713c014e8aefc449c45` on
  `work/2026-12-31-pt-0043-80d051d46eb7` (four commits over the scope base
  `9405477cff2c1740b309633036263694de77abe7`; `origin/main` is still at that
  base, so this is a pre-landing review).
- **Partition:** PT-0043 / SL-0042, requirement
  `product-accelerator:product-accelerator-22`, tasks 16.1–16.3. The claim is
  `in_review`, holder `integration-62`, every commit carries `Slice: SL-0042`.
- **Verdict:** REVIEW PASS at `4c7fef7a2b5f7bd5c673d713c014e8aefc449c45`. No
  blocking defect; one medium and several low notes, none a code defect.
- **Labels:** *inspected* = read from disk at this SHA; *measured* = a command
  was run at the revision named; *inferred* = conclusion from stated measured
  facts; *NOT_RUN* = not reproducible here, with its blocker.

## 1. Scope (`git diff --stat 9405477..4c7fef7`, inspected)

Fourteen files: the two new kernels and the fused launch seam
(`cuda/matvec.cu`, `cuda.rs`), `cuda/tuning.rs`, the settings plumbing
(`settings.rs`, `qwen35.rs`, `lib.rs`), the metrics doc comment, the install and
example surfaces, the evidence record, the README status and alpha.74 record,
and `tests/test_installer.py`. Nothing unrelated rode along, and `tasks.md` and
the closure row are untouched — ticking them stays the auditor's step.

## 2. The six acceptance points

**(1) Baseline and bottleneck, prefill and decode separate — PASS (inspected).**
The record reports decode as `total_ms - prefill_ms` and gives prefill means of
its own (1295 / 1301 ms warm, ~45 vs ~47 tokens/s), and the baseline section
carries the launch/copy/allocation counts that name the bottleneck (two H2D
copies plus a sync per projection). The prior fused profile removes the partial
buffer and one launch and keeps the same H2D/D2H counts, which is what makes
"host round trip and synchronization, not the reduction launch" the right
conclusion. Prefill and decode are never conflated into one number.

**(2) The kept optimization improves same-cell decode beyond run variance, and
the correctness suites pass — PASS, thin (inspected + measured).** Baseline
samples 25.98 / 25.90 / 25.56 (range 0.42, mean 25.81) and kept samples
26.38 / 26.56 / 26.53 / 26.50 (range 0.18, mean 26.53): the arms separate, and
a permutation test on those recorded samples is one-sided p≈0.03. The final
`split` arm (26.55 / 26.44) reproduces the kept band at p≈0.10 with n=2. The
mechanism is coherent and the counters corroborate it: the allocation count and
bytes are unchanged before and after (127,414 calls, 10.606 GB vs the prior
10.64 GB), because the counters do not count the two removed memsets. Caveat
recorded as F1. Correctness: my wrapped run at `15271ac` (`scripts/rebuild.py`
around `cargo test --locked --all-features` and
`cargo clippy --locked --all-targets --all-features -- -D warnings`) exited 0
with nvdriver `758e7e4f…` and Rust 1.101.0 — the same identities the record
cites, at a newer tip. A second wrapped run counted the suites: 104 suite
results, `passed 615, failed 0, ignored 137`, exactly the record's 615.
`python3 -B tests/test_installer.py` expectation matches
`scripts/chat.json.example` key for key.

**(3) Negative results recorded, reverted code absent — PASS (inspected).** Five
reverted rows (fused-as-auto, two combined-upload variants, three `BLOCK_ROWS`
values) plus the slice-count screen are all kept as negative results with their
samples, and none of that code is in the tree: no `CudaView`, no combined
upload, no derived scale pointer, and `BLOCK_ROWS` is still 128. The fused
kernel is present only as an explicit choice, which is exactly the recorded
disposition.

**(4) `auto` from VRAM; explicit settings untouched — PASS (inspected).**
`resolve` reads `ctx.total_mem()` once and derives only the two kernel booleans;
`Settings::load` resolves `kv_type`, `context` and `max_new` on their own paths
and `q6k_chunks` separately, and nothing in the tuning path writes them.
`decode` auto is fused below 3 GiB and split at and above it, which is the
measured cell's side; prefill auto is split at every size. The record labels the
sub-3-GiB arm `[inferred]`/unmeasured rather than claiming it. The defaults are
behaviour-preserving: `q6k_chunks: 0` produces `blocks.clamp(1, 32)`, the same
slice count the old `blocks.min(32)` did. See F4 on the second env layer.

**(5) Uninitialized output and partial buffers are fully written before any read
on every path — PASS (inspected).** I checked every `alloc` site against the
kernel that fills it:

- `matvec_q6k_q8k` and `matvec_q6k_q8k_batch` write the partial slot
  unconditionally for every in-range `(slice, row)` and store `0.0f` when the
  slice range is empty (`first >= last`), so `reduce_q6k_partials`, which reads
  only in-range rows in ascending slice order, never reads an unwritten slot.
  Padding rows in the tail block are written by neither kernel and read by
  neither.
- `matvec_f32`, `matvec_f32_batch`, `matvec_q6k_q8k_fused` and
  `reduce_q6k_partials` each store every in-range output, and each launch grid
  covers exactly `rows` (and `batch`/`chunks`).
- The fused kernel writes its shared `partial[]` for every thread before
  `__syncthreads()` and reads only slices `< chunks`; `chunks` is clamped to
  `blocks` and to 32, so no slice is empty in practice and `blockDim.y` stays
  within the block limit.
- Every download follows a successful launch on the same stream; on a failed
  launch the buffer is dropped and never downloaded, so no error path exposes
  it. Empty inputs return before any allocation.

No path reads a slot without a prior write. The argument is inspection-only;
there is no automated control for it (F6).

**(6) No qualification or competitor overclaim; labels honest — PASS.** "No
qualification or competitor claim", "no P5 qualification, a product speed/fit
claim or a competitor comparison", and "not sustained qualification runs" all
appear; no competitor was built; the closure row stays `PARTIAL`/`NOT_RUN`. The
`[measured]`/`[inspected]`/`[inferred]` labels match what I could reproduce,
with the two wording gaps in F2 and F3.

## 3. Release record and gate outcomes (measured)

- `scripts/check-release.py` cannot pass at this HEAD by design: the tag is cut
  at landing. I created the tag on the release commit `081071b` in a throwaway
  clone and the gate printed exactly the record's line:
  `PASS count=0 limit=5 remaining=5 latest=v0.1.0-alpha.74 head=081071b… next=v0.1.0-alpha.75`.
  At the pre-tag release commit `--candidate v0.1.0-alpha.74` refuses with
  `cadence overrun: count=7 since v0.1.0-alpha.73 reached limit=5`, the
  documented recovery this record closes.
- `openspec validate --all --strict`: `Totals: 64 passed, 0 failed (64 items)`,
  matching the record.
- The README keeps exactly one `## Latest alpha:` block and no legacy
  `## v0.1.0-alpha.N` section.
- The record's "615 / 609" all-features totals differ by the six new tests
  (two in `tuning.rs`, four in `settings.rs`), so the count moves are accounted
  for.

## 4. Findings — none blocking

**F1 — MEDIUM, evidence strength (no code change).** The record contains one
same-build warm set (output-only uninit) spanning 25.91–27.00 tokens/s, a ~4.2%
spread that is larger than the claimed 0.69–0.72 tokens/s (2.5–2.8%) effect, and
the cells were not interleaved A/B in one session (alternation is described for
`auto`/`split` only). The kept-versus-baseline arms still separate on the
recorded samples and the two-step dose response is monotone, so this does not
block; but before the figure is quoted outside this cell or strengthened in a
later record, run one interleaved baseline/kept session with at least five warm
samples each, and cite that instead.

**F2 — LOW, arithmetic drift.** README says 25.81 → 26.53 is "about 2.6%"
(the pair is +2.8%) while the evidence says "about 2.5%" for the final split
mean 26.50 (+2.7%). Pick one arithmetic and reuse it; both currently understate
slightly, so no overclaim.

**F3 — LOW, unscoped baseline claim.** The baseline launch/copy profile and the
25.81 arm are cited as "[measured, prior PT-0043 profile log]" with no code
revision; only the final build `15271ac` is named. Repo practice wants the
command and revision on a measured claim.

**F4 — LOW, two override layers.** Besides the documented `RUSTILIO_CHAT_*`
variables, `Cuda::with_tuning`/`Cuda::new` apply `RUSTILIO_Q6K_DECODE`,
`RUSTILIO_Q6K_PREFILL` and `RUSTILIO_Q6K_CHUNKS` from `CudaTuning::from_env`,
which are documented only in the `tuning.rs` doc comment and silently override
an explicit settings-file or `RUSTILIO_CHAT_*` choice. `auto` never rewrites an
explicit choice, so the acceptance point holds, but document the precedence in
`docs/INSTALL-ENGINE.md` or drop the second layer. Side effect: `Cuda::new`, the
constructor the `#[ignore]`d device tests use, now reads process environment.

**F5 — LOW, rounding on a negative result.** "About 9% below split" matches the
old-build row (25.81 → 23.56, 8.7%) but not the new-build row that the final
tree ships (25.81 → 23.72, 8.1%). The direction is right; say 8%.

**F6 — INFO, no automated control.** Nothing asserts the write-before-read
argument or fused-versus-split equality; the two existing Q6_K device tests are
`#[ignore]`d. A cheap future control is a device test that runs both kernels and
compares bit for bit.

**F7 — INFO, tautological test.** `auto_tuning_does_not_change_explicit_listener_settings`
resolves a separate `CudaTuning` and asserts an unrelated `Settings` value is
unchanged; no code path could fail it. It documents intent rather than testing
plumbing — a settings-file load with an explicit `kv_type`/`decode_kernel`
asserted end to end would be stronger.

**F8 — INFO, stale comment.** `CudaCounters::allocate`'s doc still says "Every
`alloc_zeros::<T>(n)`" although the two new call sites use the non-zeroing
allocator.

**F9 — INFO, landing step, not a defect.** `v0.1.0-alpha.74` is not in this
clone and `origin/main` is still at the scope base, so the README `Verify:` line
becomes literally true only when the lead pushes main and the tag together. The
line reproduced exactly under that simulation (section 3). The record also omits
the pre-tag `count=7` refusal sentence that alpha.73 carried; the gate prints a
`recovered an overrun` row for this window.

## 5. Verdict

reviewed at `4c7fef7a2b5f7bd5c673d713c014e8aefc449c45`

REVIEW PASS at `4c7fef7a2b5f7bd5c673d713c014e8aefc449c45`. No blocking finding.
Required before the next record reuses this measurement: F1 (one interleaved
A/B session). Suggested with the next touch of these files: F2, F3, F4, F5.
