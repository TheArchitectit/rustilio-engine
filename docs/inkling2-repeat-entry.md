# Inkling-2 Mini first repeated-layer controller operators

This bounded CPU diagnostic verifies the first cross-pass messages and the four physical layer-6 rank-64 controllers from the exact external [Unsloth pack](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Inkling-2-Mini-UD-Q4_K_XL.gguf). It does not execute a second-pass attention or MLP sublayer.

At the first repeat entry, four independent learned queries mix the saved first-pass layer-11 block output and final first-pass layer-17 output, in that order. The resulting messages are addressed separately to Q, K, V and MLP. The current Q/K/V input is the layer-6 depth mixture of the embedding and restored layer-5 prelude output. Each controller RMS-normalizes copies of its current input and message for the rank-64 down projection, applies separate tanh gain and forget projections, and combines the original unnormalized vectors. The MLP's current input in this diagnostic is a fixed independently checked vector from the first pass, not a real second-pass post-attention input. Only its message is chained in the Rust-first-pass comparison.

The proof uses 13 new SHA-pinned provider spans totaling 9,474,048 bytes and five real causal positions (`10, 50, 4096, 8901, 50`). It compares message mixture weights and vectors, current inputs, rank states, gain and forget gates, and all 46,080 controller output values in each mode under `0.009 + 0.003 * abs(reference)`, unchanged. No checked stage misses the bound. Max absolute controller-output differences:

| Branch | Same independent inputs | Rust first-pass predecessors |
| --- | ---: | ---: |
| Q | 0.00002193451 | 0.0008209944 |
| K | 0.000024795532 | 0.0014954805 |
| V | 0.00001335144 | 0.0016000271 |
| MLP, fixed current input | 0.000021219254 | 0.0010938644 |

The worst absolute difference across all seven measured stages was 0.0017536879 in chained Q/K/V current inputs. With the same independent inputs, refusing the final MLP forget-matrix read and retrying produces bit-identical controller outputs. This test does not exercise causal cache or convolution updates because the controller adapter is stateless. The earlier six raw global K-convolution misses at [layer 5](inkling2-global-prelude.md) and [layer 11](inkling2-core-global.md) remain documented and separate from their isolated passes.

Use `PYTHON=<python with gguf and numpy> bash scripts/check-inkling2-repeat-entry.sh` to replay the provider ranges and run the controller gate. Complete repeated-layer execution, cross-pass cache policy, later visits, coda, logits and text generation remain unproved.
