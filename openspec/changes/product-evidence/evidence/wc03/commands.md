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

## Entry of 2026-12-28: what the CPU oracle of P1.2b adds to this record

Written by the records pass of partition PT-0002. Nothing above is changed.
Every statement here is `inspected` in the file named beside it. Nothing was
run for this entry. The oracle run it rests on is the one recorded in the
dated entry at the end of
`openspec/changes/product-core/evidence/p12b/00-declarations.md`.

No statement above is contradicted. Five are explained further.

1. **The types of the tensors.** `inspect-gguf` above reports 140 tensors of
   type 0 and 195 of type 14. So the file does not hold every tensor in one
   type. The reader of the CPU oracle decodes three types for this family,
   Q6_K, F32 and F16, and refuses any other by name (`decode` in
   `src/oracle/qwen35_model.rs`, lines 363 to 386). Whether a given tensor
   of the held file is Q6_K or F32 is not recorded in this tree: the only
   record of the file's tensors is the type count above.
2. **The shape of the trunk.** The commit messages of the branch record
   what the oracle printed and read from the held file; no captured output
   is in this tree. The trunk holds 24 layers, and the 25th block is the
   prediction layer (message of `4236bd0`). The header holds 335 tensors,
   195 Q6_K and 140 F32, in 25 blocks (message of `0170b42`). The oracle
   reads a trunk layer's tensors under `blk.<layer>.<name>`
   (`src/oracle/qwen35_model.rs`, lines 136 to 238) and reads no prediction
   layer in its main pass. The per-tensor table of the held file is not in
   this tree, so this entry gives no count of tensors per type for each
   block.
3. **The logit comparison.** It stays `NOT_RUN`. This tree holds no logits of
   a runtime and no logits of the reference for this artifact. What exists
   now is one thing: a digest of the oracle's logits at each compared
   position of the cases S-1 to S-6, in
   `tests/fixtures/graph_oracle/q35_pins.bin`. A digest is not a logit value
   and it is not a comparison.
4. **The token stream.** "No engine-side token stream exists for M-13 at this
   revision" stands for `efbd62f`, the revision it was written at. Two things
   exist on 2026-12-28:
   - The CPU oracle of P1.2b, in this repository, produces a stream for
     M-13. It equals the reference stream recorded above at every
     teacher-forced position of S-1 to S-6, with the pinned stop token and
     stop reason. It differs from it at 2 of the 57 positions of T-20,
     position 7 and position 53. T-20 is recorded as a failed case of the
     oracle, and its cause is open.
   - The engine gained a Qwen3.8 text path in `src/qwen35_generate.rs` and
     `src/qwen35_head.rs` (commit `43f06b1`, 2026-12-28). It is not run
     against M-13 in this tree, and no stream of it is recorded. The
     comparison of the runtime against the oracle is not yet measured.
     Correction, 2026-12-29: it was measured at `488a516` and failed at all 36
     compared positions (`openspec/changes/product-core/evidence/p12b/00-summary.md`).
5. **The empty system block.** The frozen corpus renders a system message
   with empty content as one `system` block with no text
   (`openspec/changes/product-evidence/corpora/c-cal-1/README.md`, "System
   prompt", and `scripts/wc03-calibration-corpus.py`, line 98). The template
   path of the engine writes no `system` block when the merged system and
   developer text is empty (`src/qwen36_chat.rs`, lines 136 to 148). So the
   two paths give different text, and different token ids, for a prompt with
   an empty system message. P1.2b therefore compares from token ids. The
   engine's tokenizer loader also refuses the tokenizer file of this family:
   it accepts one file of 12,807,982 bytes with the digest it pins
   (`src/qwen36_tokenizer.rs`, lines 6 to 7 and 22 to 33), and the family's
   file is 12,809,320 bytes. Neither path is used for the reference stream
   above, which the family tokenizer produced.
