# WC-03 first run - commands, versions and provenance

Date: 2026-12-27. Corpus `C-CAL-1` freeze hash
`bd4ec17461917c8958271cbc90c82fbe8a6024626dc9a5f19efc7435755c09e4`.
Artifact: manifest row M-13, 1,606,323,584 B, whole-file SHA-256
`0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`.
The artifact's path and file name are not recorded (D-REV-1). Every command
below takes it as `$M13_GGUF`, resolved locally from that measured identity. The
first-measurement check (D-LI-03 as amended) was repeated before any run:

```
stat -c '%d %i %s %y %z' "$M13_GGUF"
sha256sum "$M13_GGUF"      # 0c9fc69b...eba8d4df - matched the established value
```

The tuple (1,606,323,584 B, inode 18874384) and the digest matched the manifest
row and the amendment record; no mismatch occurred.

## Engine side (runtime under test)

```
git -C <worktree> rev-parse HEAD            # base: origin/main (efbd62f)
cargo build --release --locked --features gguf
target/release/rustilio-engine inspect-gguf "$M13_GGUF"
target/release/rustilio-engine plan-qwen36  "$M13_GGUF"
cargo build --release --locked --features local-chat-api
target/release/rustilio-engine serve-qwen36 "$M13_GGUF" <tokenizer.json> 18083 1024
```

Recorded outputs:

- `inspect-gguf`: `{"alignment":32,"architecture":"qwen35","ggml_types":{"0":140,"14":195},"index_data_offset":10962048,"metadata_fields":35,"scope":"gguf_v3_index_only","tensors":335}`
- `plan-qwen36`: `error: Qwen3.6 index plan: unsupported base or MTP layout` (exit 1). The planner admits only `qwen35moe` with 41 blocks, embedding 2048, SSM inner 4096 and the 22,853,663,008 B layout.
- `serve-qwen36`: `error: invalid request: local chat requires the exact complete Qwen3.6 GGUF (only the pinned artifact is servable)` (exit 1). The server pins `PACK_SIZE = 22_853_663_008` and `PACK_SHA = 55983c5a...` before reading the header, and `Qwen36Chat::bind` additionally requires architecture `qwen35moe`, chat-template SHA-256 `55d49314...` and EOS 248046.

No engine-side token stream exists for M-13 at this revision.

## Reference side (independent same-artifact CPU implementation)

llama.cpp source `fd36a77cf9f29abaabf0ab43dbd0667110077e15` ("sampling: take
top-k candidates straight from the logits when possible", 2026-12-27), reported
by the built binary as `version: 1.2.0-dev (build 1, commit fd36a77)`, GCC
15.2.0.

```
git clone --depth 1 https://github.com/ggml-org/llama.cpp
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release \
  -DGGML_CUDA=OFF -DGGML_VULKAN=OFF -DLLAMA_CURL=OFF -DGGML_NATIVE=ON
cmake --build build -j 16 --target llama-cli llama-tokenize
```

The reference token stream is produced by `scripts/wc03-reference-driver.cpp`
(SHA-256 `56675df50511a24b6becc41237114034fb091bc09b141f3e9df41c42b52416be`),
a thin harness over `libllama`: `llama_tokenize(add_special=false,
parse_special=true)`, chunked prefill at `n_batch = 2048`, `n_ctx = 4608`,
16 threads, greedy argmax sampler, stop on the listed token IDs. It performs no
template rendering, sampling, normalization or model-specific logic. Build:

```
g++ -O2 -std=c++17 -I llama.cpp/include -I llama.cpp/ggml/include \
  scripts/wc03-reference-driver.cpp -o wc03_ref \
  -L llama.cpp/build/bin -lllama -lggml -lggml-base \
  -Wl,-rpath,<llama.cpp>/build/bin
```

Per fixture (rendered prompt file -> stdout JSON):

```
wc03_ref gen "$M13_GGUF" <prompt.txt> 512 4608 <stop_ids> <out.json>
```

`<stop_ids>` is `248046` for S-6 and the long-context cell, and `248059`
(`</tool_call>`) for T-20. EOS 248046 is always a stop. Raw outputs are in
`raw/`.

### Template and tokenizer equality

- Template: the artifact's `tokenizer.chat_template` (SHA-256
  `273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80`) is
  rendered by `jinja2` `ImmutableSandboxedEnvironment(trim_blocks=True,
  lstrip_blocks=True)` with `raise_exception`; the same rendered text is what the
  reference tokenizes, so both sides share one render by construction.
- Tokenizer: the family `tokenizer.json` (12,809,320 B,
  SHA-256 `0997f410c57a1f4e53b09e4be8f4a172d90edd9564368fb0847030937229b9f3`,
  declared before transfer and verified on arrival) produces identical IDs to
  the GGUF tokenizer for all 27 rendered prompts and for the special probes
  (`<|im_end|>` 248046, `<|endoftext|>` 248044, `<|im_start|>` 248045,
  `</tool_call>` 248059); the probe pair is archived in `tokenizer-probes.json`.
- `scripts/qwen36-chat-oracle.py` is **NOT_RUN for this artifact**: it is
  pinned to the 22,853,663,008 B packed artifact (`PACK_LEN`, header
  `c459e3b5...`, template `55d49314...`, tokenizer `5f9e4d49...`) and requires a
  16 MiB `ranges-compact.bin` prefix. Run against this corpus directory it fails
  opening `ranges-compact.bin`; given the M-13 header as that file it raises
  `wrong pinned artifact`. It cannot prove template/tokenizer equality for M-13;
  the checks above substitute for it and are labelled as such.

### Logits

`NOT_RUN`: teacher-forced logits are compared on matched positions between the
runtime and the reference; there is no runtime-side stream for M-13, so no
matched position exists. No reference-only logits are recorded as a comparison.
