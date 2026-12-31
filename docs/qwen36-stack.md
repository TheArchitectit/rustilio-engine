# Qwen3.6 four-block CPU control

This is the first four complete blocks of the exact Strata v0.2.38 Qwen3.6 GGUF in [the original range proof](qwen36-gguf.md), starting from real embedding rows. Blocks 0, 1 and 2 use recurrence. Block 3 uses full causal attention. Each block has both RMS norms and residuals, the actual mixer and routed/shared MoE. All reuse the same prepared backend and expert projection code. Source ordering is described in [the first-block proof](qwen36-block.md).

Two interleaved requests submit the checked token IDs `[760,6511,314]` and `[2010,4138]`. An independent NumPy FP64 whole-sequence implementation feeds each block from its own preceding output, not a RUSTILIO intermediate. It uses separate GGUF decoding, a causal attention matrix and independent expert selection. The gate checks 132,225 scalar values and 160 exact ordered expert IDs over the two sessions.

| Block | Mixer | Output values compared | Max output error | Min top-8 cutoff gap |
| --- | --- | ---: | ---: | ---: |
| 0 | Recurrent | 10,240 | 1.84774399e-6 | 0.05265139 |
| 1 | Recurrent | 10,240 | 1.66893005e-6 | 0.06548982 |
| 2 | Recurrent | 10,240 | 1.13248825e-6 | 0.02200255 |
| 3 | Full attention | 10,240 | 1.13248825e-6 | 0.03217822 |

The test also checks each mixer output, MoE output, routing weights and request state. Recurrence state is sampled along a deterministic stride. Block 3 compares every accepted rotated key and raw value, with maximum errors `1.47819519e-5` and `6.43730164e-6`. The largest absolute error in any diagnostic was `6.10351562e-5` in a block-1 history sample and passed the combined tolerance (per-field absolute threshold plus `4e-5` relative). New mixer state stays provisional until there is a successful candidate from every block. Denying a real selected down-projection range in block 3 at each noninitial position proves that the preceding three recurrent states, their histories, prior KV rows and all four positions remain exactly unchanged. The same call then succeeds after restoring the verified range and matches the oracle. No attention prefix is cloned to commit a new KV row.

Reproduce with Rust, `gguf==0.19.0`, `numpy==2.2.6`, network access to the pinned object, and sparse-capable scratch storage:

```bash
PYTHON=/path/to/python bash scripts/check-qwen36-stack.sh
```

It verifies 465 ranges (412,531,584 bytes beyond a separately pinned 16 MiB prefix). 327 span pins are new; the rest come from the exact previous receipts. The sparse carrier is temporary and neither checkpoint data nor generated reference vectors are shipped. Run the range gates sequentially to keep only one carrier. This is a four-block bounded CPU prefix, not output logits, generated text, all 40 base layers, MTP, GPU or product parity. The ordinary CLI still has its prior model paths; this proof does not change them. Both CPU storage modes now reproduce this range gate; see the [memory and I/O comparison](qwen36-memory.md).
