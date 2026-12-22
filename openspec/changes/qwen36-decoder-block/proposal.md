# Complete real Qwen3.6 decoder-block slice

Compose the independently tested operators into one complete recurrent Qwen3.6 text decoder block, using real checkpoint embeddings as inputs. Verify the two normalization boundaries, both residual additions, mixer, routed/shared MoE and block output on the exact pinned GGUF. This is the first block, not a full-model adapter.
