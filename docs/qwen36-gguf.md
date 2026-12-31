# Qwen3.6: real-pack GGUF and block-0 MoE proof

RUSTILIO inspected the first exact Strata-family checkpoint used in this project and verified one feed-forward part of it on the CPU reference backend as a test-phase control. The adapter is validated by running the same layer on the device against the independent oracle; that row is NOT_RUN. This GGUF-and-block-0 proof does not itself generate a Qwen3.6 answer; answer generation arrived in later drops. The GGUF adapter shares the existing prepared projection backend with the project; it does not introduce a second runtime. The operator work that followed was the Gated DeltaNet/attention path ([the mixer proof](qwen36-operators.md)), then embedding/tokenizer, full-layer and prefill/decode verification ([the base decoder](qwen36-base.md), [the vocabulary head](qwen36-head.md), [the greedy proof](qwen36-greedy.md)).

**Drop labels.** `Drop NN` across the Qwen3.6 docs is an internal development-drop tag — the order in which each proof landed, not a release, gate or OpenSpec identifier. This GGUF proof is Drop 05 (as the [operators QA note](qa/2026-12-22-qwen36-operators.md) records); later proofs continue that sequence.

## Exact pack, permission and feasibility

- Strata v0.2.38's [tagged Qwen3.6 guide](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/docs/QWEN36.md) and [setup manifest](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/setup.py) offer `qwen36 / UD-Q4_K_XL`. Setup describes a 32 GB RAM class and NVIDIA or AMD support, with individual hardware qualifications. Nothing in this cut runs upstream code or changes its repo.
- Unsloth `Qwen3.6-35B-A3B-UD-Q4_K_XL.gguf` at `5bc3e238d916f48a861bac2f8a1990a0e9b7e98d`. The [pinned artifact listing and cards](https://huggingface.co/api/models/unsloth/Qwen3.6-35B-A3B-MTP-GGUF/revision/5bc3e238d916f48a861bac2f8a1990a0e9b7e98d?blobs=true) report public access, Apache-2.0 and an LFS object of 22,853,663,008 bytes with SHA-256 `55983c5a75a1ab969824077b3bb3de4146e82a9234072b48ad4e8f92ad3fe9f1`. This agrees with the tagged Strata manifest. The original Qwen checkpoint's [pinned license text](https://huggingface.co/Qwen/Qwen3.6-35B-A3B/raw/345d467b117d1fd5eda9b879a5988de9ae5f47a7/LICENSE) is Apache 2.0. No weights, tokenizer assets or data slices are distributed in this bundle. The upstream digest identifies the object; a full-file digest check was not performed. The actually tested prefix and ranges have their own checked digests.
- The candidate has one file and can serve bounded range requests. In contrast, the pinned [Flash-Next Q2_0](https://huggingface.co/api/models/ISTA-DASLab/Qwen3.8-Flash-Next-GSQ-RCO-GGUF/revision/ed59f92082b1e93c0e96d60a8b11aab089b52f09?blobs=true) candidate has 66,423,878,624 bytes across its two required shards in the manifest and a distinct MoE/recurrent layout. The pinned [Glimmer GSQ-RCO range](https://huggingface.co/api/models/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF/revision/50d3ef7c9a9df569ab7ada95cb9bd816bb9279e1?blobs=true) is a later architecture and its dense, multimodal path would not prove this first MoE slice. Smaller pack sizes do not prove end-to-end feasibility. This validation host had about 1.9 GiB RAM and no CUDA driver.

## Inspect an existing file

```sh
python3 -B scripts/rebuild.py -- cargo run --locked --features gguf -- inspect-gguf /path/to/Qwen3.6-35B-A3B-UD-Q4_K_XL.gguf
```

Every cargo run is one wrapped rebuild; see
[Before every rebuild](../CONTRIBUTING.md#before-every-rebuild). This path is
test-phase evidence for the GPU-only open-GGUF product target, not a CPU
product backend.

This reports `gguf_v3_index_only`, architecture, field and tensor counts, alignment, data offset and the numeric GGML type histogram. It validates the index and declared ranges against local file size. It does not authenticate file contents or load the full model. This cut's Qwen3.6 pack uses six tensor types (F32, BF16, Q8_0, Q4_K, Q5_K, Q6_K); the reader at HEAD also indexes and decodes NVFP4 descriptors for the Inkling-2 line (`src/gguf.rs:42,180`), so the six-type list is this pack's scope, not the reader's present limit. It rejects unsupported cases rather than guessing: bounded header size, counts, array/string lengths, dimensions and row buffers; wrong block widths, duplicates, nonzero padding, out-of-bounds and overlapping spans. See the [GGUF specification](https://raw.githubusercontent.com/ggml-org/ggml/master/docs/gguf.md) for format background. The first decoder keeps tensor allocation bounded and uses Candle only for dequantizing to FP32 before handing rows to the shared backend; it is not an optimized quantized runtime.

## Independently reproduce the real-pack gate

On a development machine with Python 3.10 or compatible, the wrapper's recorded Rust identities verified, and a scratch volume that supports sparse files, use the following. It reads the public pinned HF object over HTTPS; no credential or full 22.85 GB download is needed. The temporary carrier has a 22.85 GB *logical* length but only physically fetched ranges are written. Avoid scratch volume quotas that count logical lengths; it is removed when the gate exits. If the provider cannot return precise HTTP 206 ranges or a digest changes, stop without claiming a pass. No automatic full-file download.

```sh
python3 -m venv "$HOME/.venvs/rustilio-qwen36"
"$HOME/.venvs/rustilio-qwen36/bin/pip" install 'gguf==0.19.0' 'numpy==2.2.6'
export PYTHON="$HOME/.venvs/rustilio-qwen36/bin/python"
python3 -B scripts/rebuild.py -- bash scripts/check-qwen36-gguf.sh
```

The gate script drives cargo tests, so it is wrapped as one rebuild run.

- Acquire and hash a 16 MiB exact prefix, sampled quantization rows and the 29 exact ranges needed for one block-0 MoE evaluation. Python `gguf` independently reads every descriptor, plus selected architecture/tokenizer metadata. The Rust test compares all 753 shapes, types, absolute offsets and byte lengths, 16 scalar metadata entries, 3 tokenizer-array counts, and sampled values across all six real types. Two common `PreparedMatvec` invocations per sample compare against NumPy dot products.
- Independently compute one layer-0 top-8 route across 256 experts and the complete routed plus gated shared FFN math with a supplied 2,048-value hidden vector. The reference uses GGUF dequantization and NumPy FP64 math, following the [pinned upstream Transformers model semantics](https://raw.githubusercontent.com/huggingface/transformers/v5.27.1/src/transformers/models/qwen3_5_moe/modeling_qwen3_5_moe.py) for top-k normalization, SwiGLU and shared sigmoid gating. Compare exact expert IDs, router logits, route weights, shared gate and each of the 2,048 outputs. A test-only guard rejects every read outside the authenticated ranges; sparse holes cannot supply weights. These checks prove a CPU operator against the exact quantized artifact, not agreement with a live Strata engine or with original BF16 logits.
- Full-file acquisition and verification, tokenizer conformance, layer recurrence/attention, MTP/vision, text decoding, GPU behavior and speed all remain outside the acceptance of this cut. No central DevGate, RedEye or upstream reference engine was run. The tagged Strata guide names solo/batch reference gates for when real full-model and host proof is possible.
