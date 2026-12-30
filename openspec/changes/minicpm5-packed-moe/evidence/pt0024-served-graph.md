# PT-0024 evidence: identity-gated CPU served graph

Recorded 2026-12-29 on the authoring host (CPU only; no device work, no cargo
battery). This record supports requirement `minicpm5-packed-moe-03`. Everything
that needs a build, a run or the stock device is marked NOT_RUN below with its
owner and expiry; nothing here is a pass.

## Pinned artifact identity (task 2.1)

Unchanged from the PT-0022 record and re-checked against the local pack header:

- Repository: `openbmb/MiniCPM5-15B-A2.5B-GGUF`
- Commit (full SHA): `b88a7997e986940c7c55bb6f584ff73d2322ae66`
- File: `MiniCPM5-15B-A2.5B-Q4_K_M.gguf`
- Byte count: 9,115,883,936
- LFS SHA-256: `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`
- Header cross-check: `general.architecture` = `minicpm5_moe`, `general.name` =
  `MiniCPM5-15B-A2.5B-job1616654-iter000164`.

The graph binds only after `minicpm5_graph::verify_identity` streams the whole
artifact once and matches both byte count and SHA-256; a mismatch is refused
with an `invalid request` error before any tensor is read. This is `inspected`
(the constants were read from the pack on the authoring host); the streaming
re-measure itself is exercised by the ignored test below.

## Architecture binding (task 2.2, code only)

`src/minicpm5_graph.rs` binds the full 28-block graph from a checked `Index`:

- 28 blocks, hidden 2048, 32 query heads / 2 KV heads at head width 128
  (`attn_q` 2048x4096, `attn_k`/`attn_v` 2048x256, `attn_output` 4096x2048).
- Gated attention on every block: the 4096-wide attention output is multiplied
  element-wise by `sigmoid(attn_gate @ h)` before the output projection. The
  gate-before-projection order is `inferred` from the pack's `attn_gate` extent
  and the sibling gated-attention MoE graph; no in-tree reference graph exists
  to confirm it (see Open gaps).
- Block 0 dense FFN (`ffn_gate`/`ffn_up` 2048x8192, `ffn_down` 8192x2048);
  blocks 1..27 routed-plus-shared MoE through the existing `PackedMoe` transform
  (160 experts, top-16, one shared expert, `expert_weights_scale` 3.66).
- Terminal RMS norm and the untied `output.weight` head (2048x130560, Q6_K).
- RoPE at base 5,000,000 over the full head width on q and k (`inferred`
  convention, see Open gaps).
- A session-local f32 key/value cache bounded to 16,384 positions.

The tokenizer and chat binding (`src/minicpm5_chat.rs`) pin the publisher
`tokenizer.chat_template` by digest
`cc945752db555d60949b16989df4ccfeb52a313d6b4b5c5229dd786e2e9fcf1c` and require
the pinned BOS (0) / EOS (1). The renderer renders the system/user/assistant
subset in the template's shape, including the generation-prompt window, but no
test compares its output to a template-applied reference (see Open gaps).

## Pinned input

The graph gate uses a pinned token-id prompt, so it does not depend on the
tokenizer: `[0, 13, 902, 4242]` (BOS then three vocabulary rows). Any reference
token stream must be produced for exactly this prompt.

## Predeclared tolerance (declared before any run)

- Greedy token stream, stops and EOS: exact equality (zero tolerance); any
  mismatch is FAIL.
- Teacher-forced logits at the final prompt position: `atol = 1e-2`,
  `rtol = 1e-3`, checked with `check_parity`. Both thresholds were fixed here
  before the CPU or device runs, in line with the one-layer PT-0022 tolerances
  loosened for 28-block accumulation.

## Exact lead-run commands

CPU parity capture (needs the 9.1 GB pack; the ignored test streams the identity,
runs greedy twice, checks determinism and finite logits, then compares to a
reference JSON when one is supplied):

```
RUSTILIO_MINICPM5_PACK=<artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf \
RUSTILIO_MINICPM5_GRAPH_REFERENCE=<proof-dir>/graph-reference.json \
  cargo test --features gguf --test minicpm5_graph -- --ignored --nocapture \
  real_minicpm5_graph_greedy_is_deterministic_and_matches_reference
```

`graph-reference.json` schema (`{prompt:[ids], tokens:[ids], logits:[f32 x 130560], atol, rtol}`)
must come from an independent MiniCPM5 implementation, not from this graph.

Served chat on the CPU backend (lists the model and answers a chat turn):

```
cargo run --features local-chat-api -- serve-minicpm5 \
  <artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf <artifact-dir>/tokenizer.json 8093 256 96
curl -s localhost:8093/v1/models
```

Stock-device reproduction (task 2.4): the same graph prepared with the device
backend instead of `Cpu` must reproduce the CPU token stream and teacher-forced
logits within the tolerance above. Device scheduling is the lead's; no device
code or capture was run here.

## Fit and usable-context method (task 2.4, method only)

The host session holds `28 * 2 * 256 * 4 = 57,344` bytes of f32 key/value per
position, so usable context is `min(max_context accepted by the prepare bound,
bytes available / 57,344)` at the measured allocation. On the device, record the
allocator's resident bytes at `prepare` and again after prefilling increasing
lengths until a prepare or prefill step fails; the largest length that binds and
prefills is the usable context. No allocation was measured here.

## Open gaps

| Gap | State | Owner | Expiry |
| --- | --- | --- | --- |
| Greedy token stream and logits vs an independent MiniCPM5 reference (2.3) | NOT_RUN - no reference implementation on the host; llama.cpp in tree has no `minicpm5_moe` graph | lead | 2027-01-12 |
| Gated-attention element order and RoPE convention against a reference | NOT_RUN - `inferred`, unconfirmed | lead | 2027-01-12 |
| Renderer vs pinned template | NOT_RUN - the digest pin proves the template, no test compares rendered output to a template-applied reference | lead | 2027-01-12 |
| Publisher `tokenizer.json` identity pin (byte count + SHA-256) | NOT_RUN - artifact not on host; binding currently checks vocabulary only | lead | 2027-01-12 |
| CPU graph greedy run on the pinned pack | NOT_RUN - requires build/battery the lead owns | lead | 2027-01-12 |
| Stock-device reproduction of the CPU stream and logits (2.4) | NOT_RUN - no device work in this partition | lead | 2027-01-12 |
| Fit and usable-context capture (2.4) | NOT_RUN - needs the measured allocation | lead | 2027-01-12 |

No throughput or quality claim is made. No DSpark draft is involved.
