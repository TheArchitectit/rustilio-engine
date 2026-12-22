# Inkling-2 Mini complete physical layer zero

This CPU slice uses the exact release-listed external [Unsloth Inkling-2 Mini GGUF](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Inkling-2-Mini-UD-Q4_K_XL.gguf). It joins the verified [static sliding attention](inkling2-first-swa.md) and [NVFP4 routed MLP](inkling2-packed-moe.md) in the shared Rust engine. One physical layer is complete for this profile; layer 1 and later visits are not executed.

For layer zero, the embedding is the prior depth-bank state and the post-attention branch is the current state. The learned residual query weights the two RMS-normalized states. The weighted state gets the layer's MLP norm and real bias-corrected top-eight routing. The packed gate/up, SiTU, down and expert scales create an output which enters the causal post-MLP short convolution. The adapter adds that branch to the post-attention state. This order follows the [pinned CPU graph](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/engine/src/inkling2/ink_cpu_backend.cpp). It is not a claim of a bitwise Strata runner match.

Independent GGUF conversion and FP64 NumPy math use a 32 MiB prefix, 19 attention payload spans (28,802,112 bytes) and 71 MLP payload spans (144,563,712 bytes), all SHA-pinned. Across five causal positions (`[10, 50, 4096, 8901, 50]`), all 40 expert selections agree in order, 11,520 final hidden values agree, and the maximum absolute hidden error is 0.000597. The minimum cutoff margin in the tested oracle cases is above 0.001. The real test denies the post-MLP convolution after attention and expert compute. The failed token does not advance state; retried and later outputs are identical to an uninterrupted Rust traversal.

| Stage | Maximum absolute error |
| --- | ---: |
| Post-attention branch | 5.940e-4 |
| Learned depth mixture weights | 3.696e-6 |
| MLP input | 5.769e-4 |
| Router logits | 6.104e-5 |
| Expert route weights | 3.565e-5 |
| Summed routed experts | 1.325e-4 |
| Post-MLP convolution | 5.089e-4 |
| Final hidden state | 5.968e-4 |

To replay: `PYTHON=<python with gguf and numpy> bash scripts/check-inkling2-layer.sh`. Reading the remaining 17.6 GB is outside this check. No tokenizer, whole-file open or integrity, full 24-layer/48-visit graph, full logits, generation, native `.strata`, upstream run, long-context real run, or device proof is claimed. No deployment is involved.
