# PT-0012: packed Q6_K on a real model and a real device

The P4.1b evidence record, `evidence/p41b.md`, is synthetic: exact GGML output
bits on three Q6_K rows and mixed dispatch, with the open gap "no real model,
laptop or device executed." This record lands the packed-Q6_K kernel in the
real serving path for the pinned Qwen3.8 2B Q6_K artifact and records measured
device rows from the GA107M early-testing cell. The measurement record is
[docs/qa/2026-12-29-packed-kernel-window.md](../../../../docs/qa/2026-12-29-packed-kernel-window.md).

## Code that landed

| Change | Where |
| --- | --- |
| Tied head and Q6_K projections prepared and held device-resident; the host decode path no longer re-reads the artifact per token | `src/qwen35_head.rs`, `src/packed_operators.rs` |
| CUDA backend declares and implements the Q6_K x Q8_K capability | device backend module |
| Packed weights stored transposed, one super-block per warp, coalesced reads | `src/packed_operators.rs` prepare path |
| Split-K over the super-block range (`grid.y`, one `atomicAdd` per row) | `cuda/matvec.cu` |
| Fused Q4_0 cache dot and accumulate in the attention walk | `src/kv_cache.rs` |

A grouped per-key-head attention rewrite was measured, regressed the 2048-word
row (143.0 s against 118.7 s) and was reverted before landing.

## Evidence rows

`measured`, from the record above; requests through the local chat endpoint on
the laptop's RTX 3050 Ti, Q4_0 KV, context 32768.

| Row | Before | After |
| --- | --- | --- |
| 32-token answer on a tiny prompt | 45.8 s | 3.4 s |
| 512 words, 1 token | 47.3 s | 23.5 s |
| 2048 words, 1 token | 243 s | 116.3 s |
| KV A/B, 2048 words, 1 token (Q4_0 / Q8_0 / F16) | — | 116.3 / 148.9 / 220.2 s |

The before column mixes epochs: 45.8 s predates the window, the other before values were taken after the head and layout steps and before split-K and the fused attention walk. The 2048-word row re-confirmed at 116-117 s after the regrouping experiment was reverted.

The attribution that names the cause: before the head fix, one decoded token
read about 620 MiB of artifact, all of it the tied head; the 24 base layers
were already resident.

## Gates at the submitted head

- `cargo fmt --check`, `cargo test --locked`, `cargo test --locked --all-features`
  (154 result lines, all ok), `cargo clippy --all-targets --all-features -D warnings`,
  the release build and the three CPU fixtures: pass. The guarded run verified
  the paired nvdriver identity and the stable toolchain at both ends.
- The AIGGP gate fleet reports 23 OK / 6 FAIL / 3 NOT_RUN. The same six gates
  fail at the `v0.1.0-alpha.43` tag with the pinned framework (measured on a
  scratch clone of this tree at that tag): `charset` (a doubled ellipsis in an
  older product-loopback evidence text), `manifest-join` (two test names
  declared and not wired), `semantic-scan` (no TypeScript compiler API on this
  host: the gate evaluated nothing, a tooling error), `proof-gate` and
  `completion-audit` (the two FAILs `ops/ci/GATES.md` tracks as known), and
  `openspec-validate` (product-loopback). None is caused by this window, and
  none is waived here.
- `spec-index` also failed at the start of the window; it is fixed in this
  branch by regenerating the index with the pinned framework (`d876263`), a
  one-line link the generator adds.

## What this does not show

- `NOT_RUN`: any quant family other than Q6_K and Q4_0 KV. The P4.1b "
  F32/Q6_K only" limit stands for the device path too.
- `NOT_RUN`: route, gather, read-ahead and per-tier ledger rows of P4.2a. This
  window lands residency and kernels; the gather row of PT-0012 (4.2a.6–4.2a.10)
  stays open and no task row is ticked.
- `NOT_RUN`: output-quality comparison beyond the CUDA parity fixtures and two
  text reads.
