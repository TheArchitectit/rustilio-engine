# Qwen3.6 full base decoder on checked ranges

Drop 10 ran all 40 base layers and terminal RMS normalization of the [exact Strata v0.2.38 Qwen3.6 GGUF](qwen36-gguf.md) through the bounded CPU file-backed path as a test-phase control. The adapter is validated by running the same layer on the device against the independent oracle; that row is NOT_RUN. The public `PreparedBaseDecoder::prepare_file_backed_cpu` entry point reuses the same block, mixer, and MoE code as the [previous verified prefix](qwen36-stack.md). The [pinned llama.cpp graph](https://raw.githubusercontent.com/ggml-org/llama.cpp/972b5fcc19670e597f8de9bf5cacfb85752a5fff/src/models/qwen35moe.cpp) establishes the 40 base blocks, excludes the MTP sidecar and applies final normalization before the output matrix. The reference test does not execute that upstream engine.

The test starts at checked embedding IDs `[760, 6511]` from the pinned pack. NumPy independently decodes the raw GGUF ranges, feeds each layer from its own previous-layer output, and computes whole-prefix attention or recurrence, both normalized residual sublayers and the full selected/shared MoE. The two positions pass through 30 recurrent blocks and 10 attention blocks each. The accepted prefix is long enough that recurrence and attention both use prior state on the second position. This is not a raw prompt or tokenizer check.

| Independently checked | Values | Maximum absolute error |
| --- | ---: | ---: |
| Block boundaries, all 40 layers | 163,840 | 6.58035278e-5 |
| Terminal normalized hidden, before output head | 4,096 | 7.43865967e-5 |
| Selected expert weights | 640 | 4.52250242e-6 |

Combined hidden comparison bound is `5e-5` absolute plus `5e-5` relative. All 640 ordered expert choices match; the smallest eighth-to-ninth cutoff gap over the 80 routes is `0.00420196080`. The test also denies an actual selected expert range in layer 39 on the second position. All 40 positions, 30 recurrent matrices and convolution histories, and the existing KV rows for 10 attention layers remain exactly unchanged. With the span restored, the same position is accepted once and matches its reference. The independent prior four-block test still covers two interleaved requests and more positions.

## Reproduce and interpret resource evidence

```bash
PYTHON=/path/to/python bash scripts/check-qwen36-base.sh
```

Requires Rust, `gguf==0.19.0`, `numpy==2.2.6`, public access to the pinned Hugging Face object, and sparse-capable scratch storage. The gate fetches 2,476 exact pinned spans totaling 2,788,334,336 bytes, plus a separately checked 16 MiB header/index prefix. Acquisition checkpoints each completed layer; the wrapper removes its scratch on exit. On the recorded development run the 22,853,663,008-byte logical sparse carrier physically used 2,812,702,720 bytes. An independent range audit reads and verifies all cached evidence before a Rust replay. Read protection refuses holes, including the LM output weights and layer-40 MTP weights, so this is not a downloaded complete checkpoint or a proof that they were used.

One Rust process high-water mark was 211,552 KiB. Its source reported 4,639,232 bytes during setup, 6,619,833,216 bytes across setup, two accepted steps and one failed step, and a largest single read request of 2,097,152 bytes. These measurements include the test and rollback state snapshots; source bytes are not physical disk traffic. The run does not measure cold storage, deployment resource needs, or performance parity. The public path is capped locally at 1,024 positions; only two were independently verified here. No vocabulary logits, generated text, actual GPU execution, or product parity is claimed. The numerical gates that followed were the real output head ([the vocabulary-head proof](qwen36-head.md)), then tokenizer-driven deterministic generation ([the greedy proof](qwen36-greedy.md)).
