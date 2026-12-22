# Real multi-token Qwen3.6 chat

The [bounded text-only packed chat API](qwen36-chat.md) now has a real three-token CPU acceptance case. This verifies the existing `generate_chat` path without expanding its input or response contract. `ChatMessage::User("Hi")` with thinking enabled renders to 11 independently verified prompt IDs. The shared runtime's `generate_prepared_with_stops` scores those IDs, emits `8160`, feeds it back, emits `579`, feeds it back, and emits `264`. The pinned tokenizer decodes the resulting raw generated pieces as `Here's a`; it is an incomplete model text fragment, not a parsed final answer.

Requesting three new tokens with a 16-position bound stops on `TokenLimit`. At 13 positions and a request for eight new tokens, the same actual chat emits `[8160,579]`, `Here's`, then returns `ContextLimit`. Neither real trace reaches `<|im_end|>` (248046) or `<|endoftext|>` (248044). Those two stopping conditions were tested in shared-runtime fixtures; their actual generation by Qwen has not been observed in this case. The typed prompt stays in the thinking span at the start of inference, and this slice does not classify generated reasoning, find final answer text, parse tool calls, or serve a network endpoint.

## Independent proof

The independent NumPy reference starts with the previous Jinja and first-position chat proof, then uses its own complete-vocabulary argmax to choose each new feedback ID. At every position it evaluates the full token prefix through the 40 base blocks, terminal norm, and complete output head. It never uses Rust-selected routes or tokens to choose fetched evidence. The three full vocabularies contain 744,960 compared logits. A separate Rust test also checks exact ordered top-five IDs and all 40 session positions along the returned token path.

This uses selected bytes checked against exact span digests from the same pinned GGUF, not a complete model installation. The third compact source adds 317 spans (203,485,440 bytes) to the previously verified raw and first-chat sources, without modifying either previously checked source. All three sources reject holes. No packed data is included with a source checkpoint.

## Reproduce

Set up the existing fixed Python dependencies and [first-chat proof](qwen36-chat.md), then run `bash scripts/check-qwen36-chat-continuation.sh /path/to/evidence-dir`. The strict script verifies all three manifests, rerenders the actual Jinja prompt, replays independent feedback where no completed exact state exists, and checks real Rust outcomes for both stop modes and the full vocabulary. To recompute independent feedback on existing verified packed spans, move `chat-feedback-progress.json` and `chat-feedback-oracle.json` aside before running the gate. This is selected-range CPU testing, not full-file, GPU, central gate, upstream service, deployment, conversation state persistence, or performance acceptance.
