# Inkling-2 Mini first-pass static core segment

The first pass of the exact external [Unsloth pack](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Inkling-2-Mini-UD-Q4_K_XL.gguf) now reaches physical layer 10. At each of layers 7–10 the attention and MLP use their own learned query over three retained vectors: the embedding, the layer-5 prelude output, and the current state at that branch. Attention uses static causal sliding-window K/V and adds its result to the incoming residual. The later global layer 11 is outside this check.

Five real causal positions (`10, 50, 4096, 8901, 50`) use 288 new individually SHA-pinned byte ranges totaling 568,012,800 bytes. The independent GGUF and FP64 NumPy reference verifies all 160 new ordered expert selections and all 46,080 new final hidden values. The unchanged bound is `0.009 + 0.003 * abs(reference)`. The smallest corrected router cutoff gap in the new proof is 0.00047639.

| Physical layer | Max attention depth-weight error | Max MLP depth-weight error | Max final hidden error |
| --- | ---: | ---: | ---: |
| 7 | 0.00001565 | 0.00002542 | 0.00184715 |
| 8 | 0.00001377 | 0.00002590 | 0.00178909 |
| 9 | 0.00001110 | 0.00002129 | 0.00218201 |
| 10 | 0.00001180 | 0.00003338 | 0.00306702 |

The same gate also checks attention output and residual, MLP input, router logits and weights, raw expert output, and post-MLP convolution. Refusing the final layer-10 convolution read at the fourth position does not commit the token. All eleven layer outputs on retry and on the following position are bit-identical to an uninterrupted run.

Run `PYTHON=<python with gguf and numpy> bash scripts/check-inkling2-core-static.sh` to replay the exact ranges and compare them with the Rust engine. The earlier [global prelude evidence](inkling2-global-prelude.md) still records two raw K-convolution deviations from the unchanged bound; neither this cut nor a downstream pass erases them. The remainder of the first pass, repeat passes, cross-pass messages and controllers, tokenizer, full logits, generation, whole-file startup, native `.strata`, first-party execution, and device execution are outside this evidence.
