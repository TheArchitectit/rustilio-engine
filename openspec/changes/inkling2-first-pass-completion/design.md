# Design

The global Q, K and V queries at physical layer 17 each mix four state vectors: embedding, saved layer-5 output, saved layer-11 output and incoming layer-16 output. The global visit has its own causal K/V and dynamic history. The MLP uses the same three retained vectors plus the post-attention residual. Checked same-input execution and chained execution are separate, with the unchanged numerical bound. All eighteen layers commit together for one token.
