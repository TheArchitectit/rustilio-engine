# Inkling-2 Mini first-pass second static core segment

The first pass of the exact external [Unsloth pack](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Inkling-2-Mini-UD-Q4_K_XL.gguf) now reaches physical layer 16. Layer 12 uses three inputs for its attention depth query: embedding, saved layer-5 output and current layer-11 output. At the block boundary the incoming layer-11 output becomes a retained bank entry. The attention branch becomes the current state without a direct residual addition at this boundary. The separate MLP query now uses four inputs: the embedding, saved layer-5 output, saved layer-11 output, and current branch. At layers 13–16 both attention and MLP use these four entries, with the live residual appropriate to each branch. The normal attention residual addition resumes at layer 13.

The independent GGUF and FP64 NumPy reference uses five real causal positions (`10, 50, 4096, 8901, 50`) and 320 new individually SHA-pinned ranges totaling 620,436,480 bytes. All 200 ordered expert choices and 57,600 new final hidden values match the unchanged `0.009 + 0.003 * abs(reference)` bound. The smallest corrected router cutoff gap is 0.000358996.

| Physical layer | Max attention depth-weight error | Max MLP depth-weight error | Max final hidden error |
| --- | ---: | ---: | ---: |
| 12 | 0.00002319 | 0.00002474 | 0.00077105 |
| 13 | 0.00001297 | 0.00001458 | 0.00131898 |
| 14 | 0.00000930 | 0.00002259 | 0.00118101 |
| 15 | 0.00003034 | 0.00002319 | 0.00139427 |
| 16 | 0.00001130 | 0.00001195 | 0.00676787 |

Both depth mixtures, attention output and residual, MLP input, router logits and weights, raw expert output, post-MLP convolution and final hidden values pass their checks. Denying the final MLP convolution read at either physical layer 12 or 16 at the fourth position does not advance the token. The retry and the next token match the uninterrupted Rust run bit for bit at all seventeen layers.

Run `PYTHON=<python with gguf and numpy> bash scripts/check-inkling2-second-core-static.sh` for exact range replay. The six earlier unadjusted K-convolution deviations at [layer 5](inkling2-global-prelude.md) and [layer 11](inkling2-core-global.md) remain separate from the isolated same-input passes and final hidden matches. Physical layer 17, repeat passes and controller tensors, later coda visits, tokenizer, full logits, generation, whole-file startup, native `.strata`, first-party execution and device execution are outside this proof.
