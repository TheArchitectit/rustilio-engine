> Historical only: `c82c1361f1205b29e785e840039473653795b25f` (`docs/research/dense-targets.md`). Not current evidence, instructions or authorization.

# Dense target identities: Glimmer 30B and Qwen 27B

**Date:** 2026-12-24
**Queue item:** Wave 2 / 20
**Scope:** metadata inspection only. No weights downloaded, no device work.

These are the exact artifacts the dense work must target. Both are dense
SwiGLU text trunks. Neither has an engine adapter yet, and both inspected
GSQ-RCO packs use GGML codecs the engine currently rejects at index time.

## Meta Muse-Glimmer 1.5 30B

| Item | Value |
| --- | --- |
| Base model | `meta-models/Muse-Glimmer-1.5-30B` @ `4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa` |
| Pack repo | `ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF` @ `50d3ef7c9a9df569ab7ada95cb9bd816bb9279e1` |
| Inspected file | `Muse-Glimmer-1.5-30B-GSQ-RCO-IQ2_XS.gguf`, 10,989,277,440 B, SHA-256 `06ad2611f6118d314d478f52d9b99bc74e58e6185b6f7fe923e3d97ce81f9484` |
| License | Apache-2.0 |
| Architecture | `muse-glimmer`, 52 layers, hidden 6,656, intermediate 19,968 |
| Attention | 32 heads, 2 KV heads, head 128; 39 sliding (2,048 window) + 13 full |
| MLP | SwiGLU `down(silu(gate(x)) * up(x))` |
| Vocab | 202,048, untied output head |
| Packed FFN | 6,281,932,800 B = 57.2% of tensor payload |
| FFN params | 20,733,493,248 elements |
| Block quantum | 256 intermediate values (78 banks) |

Tensor layout: `ffn_gate.weight [6656,19968]`, `ffn_up.weight [6656,19968]`,
`ffn_down.weight [19968,6656]`, plus attention/norm tensors per layer. Packed
types vary per layer (IQ1_M/IQ1_S/IQ2_XXS/IQ2_XS/IQ2_S/IQ3_XXS/IQ3_S/Q2_0/Q2_K/
Q3_K/Q8_0/BF16/F32).

## Qwen3.8-27B (assumed “Qwen 27B”)

| Item | Value |
| --- | --- |
| Base model | `Qwen/Qwen3.8-27B` @ `37561816e66b5b9153b1b64c10968c18c1e6f4a0` |
| Pack repo | `ISTA-DASLab/Qwen3.8-27B-GSQ-RCO-GGUF` @ `b00a77081c17303af762b6166ebfe0f07d0bfc90` |
| Inspected file | `Qwen3.8-27B-GSQ-RCO-IQ2_XS.gguf`, 8,422,841,472 B, SHA-256 `f0ae5006da0ce6225935339e4e989369f94de95d2263cf969519f8420c9ae02c` |
| License | Apache-2.0 |
| Architecture | `qwen3_5`, 64 layers, hidden 5,120, intermediate 17,408 |
| Attention | 48 linear-attention (Gated DeltaNet) + 16 full; 24 Q heads, 4 KV, head 256 |
| MLP | SwiGLU, dense in every layer |
| Vocab | 248,320, untied output head |
| Packed FFN | 5,184,102,400 B = 61.6% of tensor payload |
| FFN params | 17,112,760,320 elements |
| Block quantum | 256 intermediate values (68 banks) |

Tensor layout: `ffn_gate.weight [5120,17408]`, `ffn_up.weight [5120,17408]`,
`ffn_down.weight [17408,5120]`. Full-attention layers use fused gated Q
`[5120,12288]`, K/V `[5120,1024]`, output `[6144,5120]`; linear layers use
`attn_qkv`, `attn_gate`, `ssm_*` tensors. Types include IQ1_S/IQ1_M/IQ2_XXS/
IQ2_XS/Q2_K/Q4_K/IQ4_XS/BF16/F32.

`Qwen3.6-27B` exists with the same dense shape but no matching GSQ-RCO pack was
identified; the owner must confirm which 27B is the target.

## Engine blocker

`src/gguf.rs` indexes only F32, BF16, Q8_0, Q4_K, Q5_K, Q6_K and NVFP4, and
Candle 0.11.1 has no IQ*/Q2_0 kernels. Both inspected packs fail at index time.
The dense adapter cannot start until the required codecs exist or a
supported-codec pack is chosen.

## What is not claimed

No download, full-file hash of the pack, model load, inference, quality or
performance. Public metadata was read from the pinned repositories.

## Sources

- <https://huggingface.co/api/models/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF>
- <https://huggingface.co/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF/raw/50d3ef7c9a9df569ab7ada95cb9bd816bb9279e1/tensor-allocation/Muse-Glimmer-1.5-30B-GSQ-RCO-IQ2_XS.rco-allocation.txt>
- <https://huggingface.co/api/models/ISTA-DASLab/Qwen3.8-27B-GSQ-RCO-GGUF>
- <https://huggingface.co/ISTA-DASLab/Qwen3.8-27B-GSQ-RCO-GGUF/raw/b00a77081c17303af762b6166ebfe0f07d0bfc90/tensor-allocation/Qwen3.8-27B-GSQ-RCO-IQ2_XS.rco-allocation.txt>
- <https://huggingface.co/Qwen/Qwen3.8-27B/raw/37561816e66b5b9153b1b64c10968c18c1e6f4a0/config.json>
- <https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B/raw/4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa/config.json>
