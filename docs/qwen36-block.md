# Qwen3.6 first decoder block

This CPU control, run on the reference backend, starts at actual token embedding rows in the same [pinned Strata v0.2.38 Qwen3.6 pack](qwen36-gguf.md) and ends at the output of block 0. It uses the existing [recurrent mixer](qwen36-operators.md) and the existing MoE projection interface, not a separate inference runtime. The [pinned llama.cpp graph](https://raw.githubusercontent.com/ggml-org/llama.cpp/972b5fcc19670e597f8de9bf5cacfb85752a5fff/src/models/qwen35moe.cpp) and [tagged Strata kernel](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/engine/src/qwen35/q36_engine.cu) establish the order: input RMSNorm, Gated DeltaNet, add the original input, post-attention RMSNorm, routed plus shared MoE, and add the pre-MoE residual. Both norm weights already include the converter offset.

Two independent requests use embedded token IDs `[760,6511,314]` and `[2010,4138]`, interleaved across five positions in total. IDs and embedding rows come from the pinned GGUF, not a tokenizer invented for this test. The independent oracle decodes GGUF bytes separately, uses NumPy FP64 for the numerical reference, picks its own routed experts, and checks each span against fixed hashes before use. Packed data is not included in the deliverable.

| Stage | Compared values | Max absolute error |
| --- | ---: | ---: |
| Input embedding | 10,240 | 0 |
| Mixer input RMSNorm | 10,240 | 1.52587891e-5 |
| Recurrent mixer | 10,240 | 1.72853470e-6 |
| Mixer residual | 10,240 | 1.72853470e-6 |
| Pre-MoE RMSNorm | 10,240 | 1.12056732e-5 |
| Router logits | 1,280 | 1.76429749e-5 |
| Expert weights | 40 | 7.30156898e-7 |
| Shared gate | 5 | 1.63912773e-7 |
| Combined MoE output | 10,240 | 1.49011612e-7 |
| Full block output | 10,240 | 1.84774399e-6 |

Comparison uses per-stage absolute thresholds plus relative tolerance of `2e-5` (embedding exact). All 40 ordered expert IDs matched; across requests, 37 experts were used, and the smallest score gap between the eighth and ninth specialists was `0.0526513857`. Wrong embedding IDs, invalid input and failure when reading a real selected expert range do not consume a position. The failure test removes an actual down-projection span after the session has accepted a prefix, then verifies recurrent state and convolution history bit-for-bit before retry. Only a successful full block publishes new mixer state.

```bash
PYTHON=/path/to/python bash scripts/check-qwen36-block.sh
```

Use the same Python packages as the operator gate (`gguf==0.19.0` and `numpy==2.2.6`), Rust, network access to the pinned public object, and sparse-capable scratch storage. The script checks 132 spans totaling 112,102,784 bytes plus the independently pinned 16 MiB prefix, and removes the temporary sparse carrier when done. Run the range scripts separately on a host with limited logical scratch. This gate does not verify the whole-file digest, run an upstream engine, or generate text or logits. It does not cover other decoder layers, cross-layer execution, full attention inside a block, the tokenizer/template, GPU, or product/performance parity.
