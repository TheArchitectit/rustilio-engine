# PT-0043 evidence: the served laptop performance loop

Recorded 2026-12-31 on the laptop test cell (RTX 3050 Ti, 4 GiB nominal;
CUDA reports 3,875,274,752 bytes = 3.61 GiB). This record supports
`product-accelerator:product-accelerator-22`. It is a performance measurement
on one laptop, not a P5 qualification, a support claim or a comparison against
another engine. No competitor engine was built or run.

## Cell, build and method

- Model: Qwen3.8 2B Q6_K with its tokenizer, served through
  `POST /v1/chat/completions` on loopback. KV type `Q4_0`, context 32768,
  `max_new` 512.
- Code revision: `15271acda15f12b61cf780ea0e39119f3fd2026b`.
- Build: `cargo build --release --locked --features
  served-reference-path,cuda-counters`; the user service was restarted for
  every mode so no stale process held the port.
- Workload: the fixed 61-token CSV-script prompt used by the earlier PT-0043
  profiles, a 4-token warm-up request, then a 256-token measured completion.
  The server's `prefill_ms` and `total_ms` are the timing source; decode is
  `total_ms - prefill_ms`. The first request after a restart is a cold-boost
  outlier and is excluded from the warm means. Modes alternated direction
  each round to remove ordering bias.
- The profile rows use a 281-token completion of the same prompt. Counters
  are the engine's own `PROFILE` line.

## Baseline and bottleneck (task 16.1)

The pre-change split path sustained about 26 tokens/s decode. Its profile
showed two host-to-device copies and two allocations per projection (Q8_K
values and scales), one device-to-host copy and one synchronization, plus a
partial-buffer allocation and a reduction launch for the split Q6_K path.
The earlier baseline profile recorded 127,788 launches, 63,894 syncs,
127,788 H2D copies, 63,894 D2H copies and 10.64 GB of allocations for the
281/282-token profile task [measured, prior PT-0043 profile log; the
pre-tuning source revision was not retained, so this row is historical
context rather than a same-revision control].

The fused Q6_K kernel removed the partial buffer and one launch per
projection: 63,894 launches, 1.06 GB allocated and zero scratch, with the
same H2D/D2H counts [measured, prior PT-0043 fused profile]. The remaining
bottleneck is therefore the per-projection host round trip and the
synchronization, not the reduction launch alone.

## Changes tried (task 16.2)

All rows below are same-cell decode measurements of 256-token completions.
"Warm mean" excludes the first request after each restart. Negative results
remain recorded; the reverted code is not in the submitted tree.

| Change | Warm decode samples (tokens/s) | Warm mean | Decision |
| --- | --- | --- | --- |
| Split baseline | 25.98, 25.90, 25.56 | 25.81 | baseline |
| Fused Q6_K (old build) | 23.75, 23.75, 23.44, 23.49 | 23.56 | reverted as auto; kept explicit |
| Fused Q6_K (new build) | 23.73, 23.50, 23.86, 23.81 | 23.72 | same result |
| One combined activation upload, derived scale pointer | 24.17, 24.49, 24.67, 24.60 | 24.59 | reverted |
| One combined upload, two `CudaView` arguments | 23.83, 23.81, 23.82, 23.82 | 23.82 | reverted |
| Output buffer allocated without zeroing | 27.00, 26.12, 25.91, 26.18 | 26.07 | kept as part of the pair below |
| Output and partial buffers uninit | 26.38, 26.56, 26.53, 26.50 | 26.53 | **kept** |
| `BLOCK_ROWS=32` | 20.66, 20.56 | 20.56 | reverted |
| `BLOCK_ROWS=64` | 24.21, 24.16 | 24.16 | reverted |
| `BLOCK_ROWS=256` | 25.55, 25.85 | 25.70 | reverted |

The combined-upload experiments reduced the H2D copy count but were slower
than the two direct uploads, so the copy-count reduction is not a kept
optimization [measured]. The fused kernel's launch and allocation reduction
is real, but its decode rate is about 8% below split on this cell [measured];
it remains available through `decode_kernel: "fused"` and is not selected by
`auto` here.

A slice-count screen on the split path found the default (`chunks = 0`, which
uses the projection's block count) best: 1, 2, 4, 8 and 16 slices gave about
14.05, 19.53, 23.57, 25.15 and 25.25 tokens/s respectively, against about
25.8 tokens/s for the default and for 32 [measured, screening run]. No
slice-count change is kept.

The kept change removes two device memsets per split projection: the output
buffer and the partial-scratch buffer are allocated without zeroing because
the Q6_K stage writes every output row and every (slice, row) partial,
including zero for an empty slice, before any read [inspected: kernel launch
bounds and stores]. A failed launch drops the buffer without reading it. The
counters count allocations but not memsets, so the profile's allocation count
is unchanged while the measured decode time improves [measured].

## Final measurement (task 16.3)

The final build is revision `15271acda15f12b61cf780ea0e39119f3fd2026b`.
`auto` resolves to split on this 3.61 GiB cell; the explicit `split` control
runs the same path.

| Mode | Warm decode samples (tokens/s) | Warm mean decode | Warm prefill mean |
| --- | --- | --- | --- |
| `auto` | 26.61, 26.25 | 26.43 tokens/s | 1295 ms |
| `split` | 26.55, 26.44 | 26.50 tokens/s | 1301 ms |

A final interleaved control alternated the `base` build and the kept build in
one session, six rounds, and discarded each build's first cold request. The
five warm samples per build are [measured]:

| Build | Warm decode samples (tokens/s) | Warm mean decode | Warm prefill mean |
| --- | --- | --- | --- |
| base | 28.05, 27.74, 26.78, 26.89, 26.50 | 27.19 tokens/s | 1338 ms |
| kept | 29.87, 27.91, 27.83, 27.18, 27.19 | 28.00 tokens/s | 1297 ms |

The interleaved improvement is 3.0% at the same cell and configuration
[measured]; the earlier non-interleaved confirmation was 25.81 to 26.53
tokens/s, about 2.8%. The 61-token prefill is about 47 tokens/s in the final
rows, against about 45 tokens/s for the baseline rows [measured]. These are
short served measurements, not sustained qualification runs.

Final 281-token profile [measured]:

```
launches=127414 launch_failures=0 syncs=63707 h2d_copies=127414
h2d_bytes=166556000 dtoh_copies=63707 dtoh_bytes=1059276032
alloc_calls=127414 alloc_bytes=10606177536 scratch_bytes=9546901504
reduction_scratch_bytes=9546901504 prompt_tokens=61 generated_tokens=281
prefill_ms=1283 total_ms=9489
```

The launch, copy and allocation counts remain those of the split path; the
removed memsets are not counter events. The earlier fused profile's lower
launch and allocation counts are not claimed as a speed win.

## Automatic policy and explicit settings

`CudaTuning::resolve` now uses the fused decode kernel below 3 GiB and split
at 3 GiB and above; the measured 3.61 GiB cell is in the split range. Prefill
`auto` keeps split on every size. The 3 GiB boundary is a policy choice for
small-card scratch pressure, not a measured claim about cards below the
laptop cell [inferred]. Explicit `decode_kernel`, `prefill_kernel` and
`q6k_chunks` always override `auto`; `kv_type`, `context` and `max_new` are
resolved independently and are never rewritten by kernel tuning [inspected:
`Settings::load` and `CudaTuning::resolve`].

## Correctness and remaining gaps

- `cargo test --locked --all-features`: 615 passed, 0 failed [measured].
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS
  [measured].
- `python3 -B tests/test_installer.py`: 7 passed [measured].
- The wrapped cargo/fixture gate (`scripts/rebuild.py` around fmt, both test
  suites, Clippy, release build, the three CPU fixtures, installer tests and
  the partition check) passed at nvdriver
  `55b12ff67ec5b8fb634518a992909ec87323b155`, Rust 1.101.0 [measured].
- The AIGGP suite ran at nvdriver
  `758e7e4fdd455eb0d37d3e756a79c1e64bdfaa22`: 23 OK, 7 FAIL, 2 NOT_RUN,
  with `openspec validate --all --strict` 64/64 [measured]. The red rows are
  the documented baseline debt (`semantic-scan`, `secret-scan`, `charset`,
  `manifest-join`, `openspec-proof`, `completion-audit`) plus the
  `openspec/INDEX.md` drift for the untouched `validator-conformance-corrections`
  spec; the two NOT_RUN rows are `topology-hygiene` (no deny-list) and
  `spec-state` (no published specs). No new gate row is introduced by this
  partition [inspected: per-gate logs and `docs/qa/2026-12-30-aiggp-gates-debt.md`].
- The per-projection H2D/D2H copies and synchronization remain. Removing
  them needs device-resident activation flow across projections and is the
  next optimization target.
- The below-3-GiB `auto` arm is unmeasured on a device. No same-cell P5
  qualification, product speed/fit claim or competitor comparison is made.
