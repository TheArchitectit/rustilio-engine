# Qwen3.6 exact four-block prefix

Compose the first three recurrent decoder blocks and the first full-attention block of the pinned Qwen3.6 GGUF. Take true embedding rows through four complete blocks. Keep per-request sequence positions, recurrent matrices, convolution history and attention KV transactional across the whole prefix. Prove the recurrent-to-attention boundary independently on CPU before generalizing a full-model path.
