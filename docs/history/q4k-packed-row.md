> Historical only: `c82c1361f1205b29e785e840039473653795b25f` (`docs/research/q4k-packed-row.md`). Not current evidence, instructions or authorization.

# Packed Q4_K row contract for an on-device kernel

The engine currently dequantizes GGUF rows to FP32 on the host and then hands
FP32 to the backend. That expands Q4_K from 0.5625 B/weight to 4 B/weight, about
7.1x, before any PCIe transfer. The device path must keep the 144-byte block
packed and decode inside the row kernel.

## Block

`block_q4_K` is 256 values in 144 bytes:

- `d: f16` super-scale
- `dmin: f16` super-min
- `scales[12]`: eight 6-bit sub-block scales and eight 6-bit mins
- `qs[128]`: 256 nibbles

## Reference decode

For each 64-value group, the pinned GGML code reads two sub-blocks and emits:

```text
out[0..32]  = d * sc0 * (q & 0xF) - dmin * m0
out[32..64] = d * sc1 * (q >> 4) - dmin * m1
```

`sc`/`m` come from `get_scale_min_k4`, exactly as in the pinned reference:

```text
j < 4:  sc = q[j] & 63;         m = q[j+4] & 63
j >= 4: sc = (q[j+4] & 0xF) | ((q[j-4] >> 6) << 4)
        m  = (q[j+4] >> 4)  | ((q[j]   >> 6) << 4)
```

## Kernel rules

- Decode the block in place/register; never write a persistent FP32 copy.
- Preserve the row dot's ascending-column accumulation and `fmad=false`.
- One block maps to one output dot segment; no cross-block reduction change.
- Validate block geometry and row bounds before launch; a bad block fails the
  token with no partial output.
- The controlled synthetic block in `tests/q4_k_codec.rs` (all scales 1, codes
  0xAB) is the first bit-level check for the host decoder path.
