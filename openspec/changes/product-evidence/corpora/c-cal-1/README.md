# C-CAL-1 - WC-03 calibration corpus (frozen)

Materialized from `workload-contracts.md` Sec. A.1, A.2 and A.3 for the WC-03
calibration cell on manifest row M-13 (Qwen3.8 2B Q6_K,
1,606,323,584 B, whole-file SHA-256
`0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`).
The frozen artifact's path and file name are not recorded here (D-REV-1); its
identity is the measured tuple in the manifest and this digest.

**Freeze hash (SHA-256 over `SHA256SUMS`):
`bd4ec17461917c8958271cbc90c82fbe8a6024626dc9a5f19efc7435755c09e4`.**

The freeze hash covers the seven fixture files listed in `SHA256SUMS` and
nothing else. Execution records live under
`../../evidence/wc03/` and are *not* part of the corpus freeze.

## Contents

| File | What it is |
| --- | --- |
| `s-6.jsonl` | The six `S-6` rows: exact prompt, task expectation, fixture type, the rendered prompt and its token IDs. |
| `t-20.jsonl` | The 20 `T-20` rows (4 tools x 5 argument cases): exact prompt, expected call, expected stop, plus one malformed counterpart per row. |
| `long-context-4096.*` | The 4,096-tier long-context construction: prefix lines, prompt (prefix + suffix), rendered prompt, and construction parameters (`long-context-4096.json`). |
| `freeze.json` | Artifact, tokenizer, template and decoding parameters, stop set, counts. |
| `SHA256SUMS` | Per-file digests; the freeze hash is the SHA-256 of this file. |
| `README.md` | This note (not in `SHA256SUMS`; editing it does not move the freeze). |

## Frozen construction

- **Rendering.** The artifact's own `tokenizer.chat_template` (SHA-256
  `273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80`) is
  applied unchanged through a Jinja2 `ImmutableSandboxedEnvironment`
  (`trim_blocks=True, lstrip_blocks=True`, `raise_exception` global), with
  `tools=None`, `add_generation_prompt=True`, `enable_thinking=False`,
  `preserve_thinking=False`.
- **System prompt.** "Empty system prompt" is materialized as one leading
  system message with empty content, so the template renders
  `<|im_start|>system\n<|im_end|>\n`. Omitting the system message would be a
  different freeze (four fewer prompt tokens per row); that alternative is not
  used here.
- **Tokenizer.** The family `tokenizer.json` was acquired from the upstream
  family repository under O-REV-10 with size and whole-file SHA-256 declared
  before transfer: 12,809,320 B,
  `0997f410c57a1f4e53b09e4be8f4a172d90edd9564368fb0847030937229b9f3`,
  verified on arrival. It declares 248,077 IDs (248,044 base + 33 added
  specials); the frozen GGUF declares 248,320 IDs, the extra 243 being unused
  `[PADxxxxx]` slots absent from `tokenizer.json`. Token IDs for every rendered
  prompt and for the special probes agree between this file and the GGUF
  tokenizer as read by llama.cpp.
- **Decoding.** Greedy; temperature 0; top-p 1.0; top-k disabled (0);
  repeat penalty 1.0; `max_new_tokens` 512; seed 0.
- **Stops.** Model EOS is ID 248046, the string `<|im_end|>`. The template's
  declared end-of-turn sequence is also `<|im_end|>` (ID 248046): the two
  declarations coincide, so the stop set is the single token 248046. ID 248044
  (`<|endoftext|>`) is the artifact's padding token, not a stop.
- **Tool stop.** The tool block's declared end sequence `</tool_call>` is the
  single token 248059; it is the expected stop for `T-20` rows only.

## Open items recorded at the freeze

- **No tool definitions are supplied.** The A.2 prompt is the whole instruction
  (`Call the tool <name> with exactly these arguments: <json>.`) and the
  template is rendered with `tools=None`; the template's `<tools>` system block
  is therefore not part of any fixture. Supplying a tools array would be a
  different corpus.
- **Malformed counterparts are fixtures, not scored results.** Sec. A.2 requires
  "the declared error shape", but no error shape is declared anywhere in the
  contract, the design or the repo. The 20 malformed rows are materialized and
  marked unscoreable until a shape is declared; they are never recorded as a
  pass.
- **The long-context prompt is built once.** For tier 4,096 the rule gives
  `i = 1..237`; the rendered prompt is 4,082 tokens and adding line 238 would
  reach 4,100. Expected answer: `237`.


## Ordering evidence (added 2026-12-27; this file is not in SHA256SUMS)

The corpus was frozen before the first run: the contract `declared_at` is
2026-12-27T18:23:44Z (the declaration commit time; the `declared_at` field
      itself carries the date 2026-12-27) and the first run is recorded at 2026-12-27T18:50:59Z,
and every rendered prompt id in the run record equals the frozen ids.
Honest caveat (audit F5): the freeze hash itself first appears in the run
commit, so the ordering rests on the prompt-id equality and the recorded
timestamps, not on a hash published earlier. `freeze.json` is frozen
byte-for-byte and covered by SHA256SUMS; this note is deliberately outside
the digest set so the freeze never moves again.
