# Qwen3.6 packed text chat

`qwen36_generate::FileBackedQwen36::generate_chat` accepts typed plain-text chat in the same Rust engine as raw completion. It requires the `qwen36-tokenizer` feature. There is no change to the raw completion template or its single-EOS behavior.

## Supported input

- Zero, one or two leading system/developer messages; the packed template merges two in order and normalizes them to one system turn.
- Alternating user and assistant turns, ending in a user turn. Assistant history can include a separate reasoning string. Caller options explicitly choose whether to preserve historical reasoning and whether the assistant prefix opens or closes a thinking span.
- Plain strings only. The renderer rejects unsupported order, more than 128 messages, more than 256 KiB combined supplied text, or control tokens in caller text. Vision, tool calls and tool results, inline reasoning markup in caller text, prefilled final assistant continuations and arbitrary template execution are not included. Some input the source template would accept is intentionally outside this subset.

The code checks SHA-256 `55d4931433fe502b794226ee7f4d206a6bdd436ac9f80eb7d8ebb4c639f9ea0c` of the exact [packed model revision](https://huggingface.co/api/models/unsloth/Qwen3.6-35B-A3B-MTP-GGUF/revision/5bc3e238d916f48a861bac2f8a1990a0e9b7e98d?blobs=true) Jinja bytes before using the text-chat renderer. This is the pack's own template, not the [distinct Strata Qwen4 reasoning-effort template contract](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/qwen4_dialect.py). A mismatched template disables this chat path without changing raw generation.

Chat checks that `<|im_end|>` and `<|endoftext|>` are each one token, IDs 248046 and 248044 respectively. The former is the packed primary EOS. The latter is scoped to chat here, as in the [pinned Strata generic Qwen chat termination helper](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server_parts/end_tokens.py). The shared generation loop stops before emitting or feeding back either marker. `TextGeneration.text` is raw generated model text, not a parsed assistant reply and not a safe structured action. This cut does not implement streaming classification of reasoning or tool calls.

## Reproduction

Use the pinned Python packages from [the greedy proof](qwen36-greedy.md), plus Jinja2 3.1.6. Create a strict greedy evidence folder first with `bash scripts/check-qwen36-greedy.sh /path/to/existing/evidence-dir`. Then run `bash scripts/check-qwen36-chat.sh /path/to/evidence-dir`. For template-only verification, `python scripts/qwen36-chat-oracle.py /path/to/evidence-dir` and the `real_qwen36_text_chat_matches_packed_jinja` Rust gate need just the pinned prefix and tokenizer. Python evaluates the real Jinja in the sandbox and Rust uses its typed renderer; both use the same underlying Tokenizers implementation. The strict real-model chat prefix oracle can be replayed from scratch by moving `chat-prefill-progress.json` and `chat-prefill-oracle.json` aside, leaving the checked source maps and overlay files in place.

The real-case prompt is one user message `Hi`, thinking on. The 11 rendered IDs are processed through the 40 base layers and complete vocabulary; the independent reference chooses ID 8160 (`Here`). This one-token test checks a first chat prediction, not a whole assistant answer or generated EOS. The guarded CPU evidence reuses the prior 3,914,681,344-byte compact baseline and separately retains 3,616 added packed spans totaling 2,310,888,320 bytes, with logical holes still denied. No complete GGUF install, GPU execution, upstream serving smoke, sustained chat, product endpoint/UI, throughput or central gate has been established here.
For the subsequently validated two-feedback-token path and real context stop, see [real multi-token Qwen3.6 chat](qwen36-chat-continuation.md).
