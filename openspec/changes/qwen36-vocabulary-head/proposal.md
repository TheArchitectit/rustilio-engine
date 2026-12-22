# Real Qwen3.6 packed language head and first greedy decisions

Score all vocabulary rows using the actual packed checkpoint head, bounded CPU row tiles, and shared greedy selection. Compare independent vocabulary logits and next-token IDs from real prompt token embeddings traversing all base layers. Add the pinned original Qwen tokenizer for a raw text prompt where it can be verified. Keep whole-file, free-running generation, chat, deployment and device claims separate.
