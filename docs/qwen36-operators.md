# Qwen3.6 stateful text mixer proof

Drop 06 extended [the Qwen3.6 GGUF proof](qwen36-gguf.md) on the exact same Strata v0.2.38 catalog pack. It added Gated DeltaNet recurrence (block 0) and gated causal attention (block 3), proven on the CPU reference backend as a test-phase control. Both take an externally supplied normalized hidden vector; neither computes a full decoder layer. Matrix tiles use the existing prepared backend interface. Each request owns its own recurrent state or FP32 KV cache.

| Independently compared | Values | Largest absolute error |
| --- | ---: | ---: |
| Block 0 recurrence output | 16,384 | 9.49949026e-8 |
| Recurrence state samples | 1,616 | 7.10133463e-9 |
| Convolution history samples | 552 | 9.53674316e-7 |
| Block 3 attention output | 16,384 | 7.15255737e-7 |
| Attention cached rotated keys | 4,096 | 9.05990601e-6 |
| Attention cached values | 4,096 | 6.85453415e-7 |

The two requests use five and three distinct inputs, interleaved for both mixers. The proof checks wrong mixer/layer and out-of-range source reads, wrong-size and NaN inputs, capacity rejection, and an injected error at the final projection. Failed steps must leave the previously accepted state untouched; the corrected retry must still match its reference. At the fifth recurrent position, all three convolution history slots hold prior nonzero projections, including after ring rotation.

## Reproduce

On a development host with Rust, Python, `gguf==0.19.0`, `numpy==2.2.6`, network access to the pinned Hugging Face object and sparse-capable scratch storage:

```bash
PYTHON=/path/to/python bash scripts/check-qwen36-operators.sh
```

The script verifies the 16 MiB prefix hash and 15 tensor-range hashes (65,276,672 bytes after the prefix). The publisher's whole-object SHA-256 identifies the checkpoint; this gate checks the pinned ranges, not the whole-object digest. It uses a temporary sparse carrier that appears 22,853,663,008 bytes by logical size but has only the verified ranges physically present. Do not copy it to a nonsparse service. No weights, ranges or generated oracle values are shipped. The script removes its scratch on exit; run it separately from the earlier GGUF gate if logical scratch limits are tight.

## Packed conventions and sources

The [pinned independent conversion source](https://raw.githubusercontent.com/ggml-org/llama.cpp/972b5fcc19670e597f8de9bf5cacfb85752a5fff/conversion/qwen.py) explicitly tiles value heads (including related gate, convolution, decay, and output weights) so packed keys broadcast by modulo. The [original-model reference](https://raw.githubusercontent.com/huggingface/transformers/v5.27.1/src/transformers/models/qwen3_5_moe/modeling_qwen3_5_moe.py) instead repeats keys consecutively because it receives grouped heads. The converter also stores `-exp(A_log)` and adds one to the non-GDN RMS weights. The [pinned independent llama.cpp graph](https://raw.githubusercontent.com/ggml-org/llama.cpp/972b5fcc19670e597f8de9bf5cacfb85752a5fff/src/models/qwen35moe.cpp) and [tagged Strata kernel](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/engine/src/qwen35/q36_engine.cu) corroborate per-head query/gate interleaving, gated inference and the packed recurrence interpretation. The FP64 oracle uses separate NumPy recurrence math and whole-prefix attention with a causal mask. This is not an executed llama.cpp or Strata result.

The local prototype caps a mixer session at 1,024 text positions. This is not the advertised model context length. No tokenizer, embedding, residual stack, logit or generated-token comparison is included here; nor are vision axes, MTP, packed/device KV, GPU execution, throughput, or product acceptance. The integration milestones that followed were a bounded real-block execution through residual normalization, mixer and MoE ([the first decoder block](qwen36-block.md)), then full-model loading and pinned end-to-end text/token comparison ([the base decoder](qwen36-base.md), [the vocabulary head](qwen36-head.md), [the greedy proof](qwen36-greedy.md)).
