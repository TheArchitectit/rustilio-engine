# PT-0022 evidence: pinned MiniCPM5-15B-A2.5B real ranges

Recorded 2026-12-29 on the laptop (CPU backend, no GPU). This is the
measurement behind the two closure rows in `specs/minicpm5-packed-moe/spec.md`.

## Pinned artifact

- Repository: `openbmb/MiniCPM5-15B-A2.5B-GGUF` at commit
  `b88a7997e986940c7c55bb6f584ff73d2322ae66`
- File: `MiniCPM5-15B-A2.5B-Q4_K_M.gguf`, 9,115,883,936 bytes
- LFS SHA-256: 658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523
- Local copy at `<artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf` byte-verified
  against that size; the engine test reads only the eight layer-1 tensor ranges
  (two merged spans, 437,327,392..767,056,032) through a cover that rejects any
  read outside them.

## Independent reference

`scripts/minicpm5-layer-oracle.py` (stdlib only, no engine code; sha256
`083d413efb6e4d27d995cd0386c515e7a834292bfcb816714399ddd841da4c0d`) parses the
same GGUF with its own table reader and decodes F32, Q4_K and Q6_K from the raw
block bytes, then computes the transform in FP64. `python3 -B
scripts/minicpm5-layer-oracle.py <pack.gguf> 1 > <proof-dir>/oracle.json`
rewrites the proof JSON the engine test consumes. The oracle holds the pack
resident (~9.1 GB), so run it where the pack fits. It is not engine code;
agreement is evidence.
Probe: splitmix64 unit steps scaled by 5.0, which keeps the router logits inside
+-8 (observed max 7.18) so the 4..250 bias carries the selection while the
non-saturated sigmoids grade the mixture weights.

Oracle defects found and corrected before any value was recorded:

1. Q4_K decoded in 16-byte chunks with one scale (half of every down row zero).
2. Q6_K emitted only 128 of 256 values per block.
3. F32 rows were passed through as raw bytes instead of floats.
4. The activation was `sigmoid(gate) * up`; the packed transform is
   `silu(gate) * up`, and with the probe scale the difference is four orders of
   magnitude.
5. The Q6_K block scales were treated as unsigned; ggml scales are int8.

The engine disagreed with the oracle on (4) and (5) only after those fixes; the
engine's decoders were not changed to match any defect.

## Reference and engine values

- Selected experts (16 of 160):
  `[76, 18, 46, 30, 86, 84, 97, 14, 153, 49, 20, 139, 47, 130, 155, 6]`
- Normalized sigmoid weights, first four:
  `0.063161 0.063129 0.063127 0.062773`
- Output first six: `-0.08003 -0.27748 -0.12966 0.41503 -0.09298 0.16177`
- Output digest (`sha256(struct.pack("<2048f", *values))` over the
  FP64-computed 2048 values):
  `be14512b03f17dff6cac79c87fb118a8df35a18074951df1e63ad652de5fe7ac`

Engine run (`tests/minicpm5.rs`, `--ignored`, `RUSTILIO_MINICPM5_PROOF`):
16/16 ids identical, weights within 2e-4/2e-4, routed output max error
8.23e-7 against a largest magnitude of 7.23e-1 (declared atol 1e-3, rtol 1e-4),
and a cold cover with no ranges refuses the payload. A row-span defect in the
first draft (expert spans divided by the value stride instead of the row count)
was caught by this test before submission.

## What this does not do

It binds one physical layer transform; it is not a session, tokenizer or
model-level support claim, and `PackedMoe::bind` refuses the dense layer 0.
