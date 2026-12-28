> Historical only: `c82c1361f1205b29e785e840039473653795b25f` (`docs/research/iq-q2-decoder-plan.md`). Not current evidence, instructions or authorization.

# IQ\*/Q2_0/Q2_K/Q3_K decoder plan and proven scalar prototypes

**Item:** queue 21. **Reference:** pinned GGML `llama.cpp`
`b10488-11-g1deefcca3` — `ggml/src/ggml-common.h` (layouts) and
`ggml/src/ggml-quants.c` (`dequantize_row_*` loops). Prototype module:
`src/quant_codecs.rs`; bounded checks: `tests/quant_codecs.rs`.

No model file was opened, no weight was downloaded, no device was touched.

## Why these codecs

`docs/research/dense-targets.md` records that the dense target packs carry
`IQ2_XS`, `IQ1_S`, `IQ1_M`, `Q2_0`, `Q2_K`, `Q3_K` and `IQ4_XS`. The engine's
GGUF index (`src/gguf.rs`, `Kind::from_tag`) accepted only tags 0, 8, 12, 13,
14, 30 and 40 when this plan was written. Item 33d has since added tag 42
(`Q2_0`) under the sequencing rule below: it is decoded, its 18-byte geometry is
stated in `Kind::geometry`, and the reader proves its rows against the pinned
reference. The remaining codecs below are still rejected at index time, before
any row is read.

Candle already ships GGML ports of `Q2_K` and `Q3_K`. It has no IQ decoder at
all, so the IQ codecs need an engine-owned scalar path (or a documented gate
that refuses them).

## Block geometry

| Codec | GGML tag | `QK` | Block bytes | Bits/weight | Layout (field order) |
| --- | --- | --- | --- | --- | --- |
| `Q2_0` | 42 | 64 | 18 | 2.25 | `d: f16`, `qs[16]` |
| `Q2_K` | 10 | 256 | 84 | 2.625 | `scales[16]`, `qs[64]`, `d: f16`, `dmin: f16` |
| `Q3_K` | 11 | 256 | 110 | 3.4375 | `hmask[32]`, `qs[64]`, `scales[12]`, `d: f16` |
| `IQ2_XS` | 17 | 256 | 74 | 2.3125 | `d: f16`, `qs[32] u16`, `scales[8]` |
| `IQ1_S` | 19 | 256 | 50 | 1.5625 | `d: f16`, `qs[32]`, `qh[16] u16` |
| `IQ1_M` | 29 | 256 | 56 | 1.75 | `qs[32]`, `qh[16]`, `scales[8]` |

`block_q2_K` is *not* shaped like `block_q4_K`. Q4_K leads with `d`/`dmin` and
then `scales[12]`, `qs[128]`; Q2_K leads with `scales[16]`, then `qs[64]`, and
puts `d`/`dmin` last. A row reader copied from the Q4_K path decodes every Q2_K
block into plausible but wrong floats with no error. This was the one real
layout hazard found while writing the prototypes; the exact-value test also
passes it, because it encodes the trailing position explicitly.

`IQ1_M` has no scale field at all. Its `d` is stitched out of the four high
nibbles of the eight `scales` bytes:

```text
bits = (sc[0] >> 12) | ((sc[1] >> 8) & 0x00F0)
     | ((sc[2] >> 4) & 0x0F00) | (sc[3] & 0xF000)
```

Any reader that assumes a 2-byte scale prologue will misread an IQ1_M block as
codes. The parser must special-case the missing prologue and the stitched scale
before it validates row geometry.

## Reference decode semantics

`Q2_0` (64 values): `y = ((q - 1) * d)` with `q = (qs[j/4] >> 2*(j%4)) & 3`, so
codes `00, 01, 10, 11` mean -1, 0, +1, +2.

`Q2_K` (256 values): `y = d * (sc & 0xF) * q - dmin * (sc >> 4)`, with `sc` taken
from `scales[0..16]` in emission order. Emission order per 128-value half is
`(2-bit plane, first 16 bytes, second 16 bytes)`: plane 0 covers `qs[0..16]` and
`qs[16..32]`, plane 1 repeats at `>> 2`, and the second half uses `qs[32..64]`.
Sub-block `i` owns `y[16i..16i+16]`.

`Q3_K` (256 values): `y = d * (sc - 32) * (q - 4 * !hmask_bit)`, where `q` is the
2-bit plane value and the `hmask` bit adds the 4-offset when *clear*. `hmask` is
32 bytes and is reused across both 128-value halves: the selector is a single
bit `m` that walks `1, 2, 4, ... 128` across the eight planes. This is a second
trap — indexing `hmask` per half instead of per plane reads out of bounds.

The 16 six-bit scales are packed as: byte `b` of `scales[0..8]` holds the low
nibble of scale `b` and of scale `b + 8`; byte `b` of `scales[8..12]` holds the
two high bits of scale `4k + b` at bit `2k`.

`IQ2_XS` (256 values, 32 groups of 8): each 16-bit code is
`grid = code & 511` (row in `iq2xs_grid`, 512 rows of 8 `u8`) and
`signs = code >> 9` (row in `ksigns_iq2xs`, 128 rows). Scales are
`d * (0.5 + nibble) * 0.25`, low nibble for the first two groups of a 32-value
sub-block and high nibble for the last two.

`IQ1_S` (256 values): per 32-value sub-block, `dl = d * (2 * ((qh >> 12) & 7) + 1)`,
`delta = +/-0.125` from `qh & 0x8000`, and four 11-bit grid rows
`qs[l] | (((qh >> 3l) & 7) << 8)` into `iq1s_grid` (2048 rows of 8 `i8`).
Output is `dl * (grid[j] + delta)`.

`IQ1_M` (256 values): no block scale field; per 32-value sub-block
`dl1 = d * (2 * ((sc[ib/2] >> 6*(ib%2)) & 7) + 1)` and
`dl2 = d * (2 * ((sc[ib/2] >> (6*(ib%2) + 3)) & 7) + 1)`. Row indices use
`qh[0]`/`qh[1]` high-bit masks `0x700` after `<< 8` and `<< 4`; delta signs are
bit 3 (rows 0, 2) and bit 7 (rows 1, 3) of the same two bytes.

## What item 21 proved

`src/quant_codecs.rs` decodes `Q2_0`, `Q2_K` and `Q3_K` end to end on a single
block, and splits `IQ2_XS`, `IQ1_S` and `IQ1_M` into `(grid, code, scale)`
groups. `tests/quant_codecs.rs` checks:

- block geometry against the pinned sizes, and rejection of short blocks;
- `Q2_0`, `Q2_K`, `Q3_K` exact outputs for hand-built controlled blocks, with
  the 2-bit plane ordering and the Q2_K scale/min and Q3_K `-32`/`-4` terms
  pinned by construction;
- the Q3_K scale nibble shuffle against the packing written by
  `quantize_row_q3_K_impl`;
- the IQ group split (grid index, sign or delta code, per-group scale) against
  hand-computed values, including the IQ1_M stitched scale;
- a `#[cfg(feature = "gguf")]` cross-check that `decode_q2_k` and `decode_q3_k`
  match Candle's independent GGML port bit for bit on non-uniform blocks.

## Implementation plan

Each step lands as its own queue item; none of it needs a device.

1. **32** — Q4_K row proof is done. Reuse its shape for the K-quant readers:
   keep the block packed, decode inside the row dot, never persist FP32.
2. **33a `IQ2_XS`** — add the grid/sign tables (2 KiB + 128 B) behind a checked
   index, then a decoder that turns the item-21 group split into values. Accept
   the codec in `Kind` only in the same change.
3. **33b `IQ1_S`** — add `iq1s_grid` (16 KiB) and the `+/-0.125` delta rule.
4. **33c `IQ1_M`** — same table as `IQ1_S`, plus the stitched block scale and
   the two delta-sign bit positions.
5. **33d `Q2_0`** — **done**. The only codec that needs no table: the
   `-1, 0, +1, +2` code map, an 18-byte packed-row reader
   (`decode_q2_0_row`), tag 42 accepted in `Kind` with its own geometry arm, and
   six reference blocks pinned bit for bit in `tests/q2_0_decoder.rs`.
6. **`Q2_K`/`Q3_K`** — adopt Candle's port only after the row reader stops
   treating them as Q4_K-shaped, and keep the item-21 scalar decoder as the
   independent oracle for the packed kernel.
7. **34–37** — shard operator, manifest validation, adapter and the data-gated
   layer-0 slice, in queue order.

Sequencing rule: a codec is accepted by `Kind::from_tag` only in the change
that also decodes it. Until then the index keeps rejecting it, which is the
current, safe behaviour.

## Kernel rules (unchanged from the Q4_K contract)

- Decode blocks in registers; no persistent FP32 copy of a packed row.
- Preserve ascending-column accumulation and `fmad=false`.
- One block maps to one output dot segment; no cross-block reduction change.
- Validate block geometry and row bounds before launch; a bad block fails the
  token with no partial output.
- A codec that is not decoded must stay rejected at index time.

## Not claimed

No grid table was imported, so no IQ value has been produced from a real pack.
No model load, no inference, no device kernel, no throughput or quality claim.
The inspected packs also carry `IQ2_XXS`, `IQ2_S`, `IQ3_XXS`, `IQ3_S` and
`IQ4_XS`; those are out of scope here and each needs its own decoder item.
