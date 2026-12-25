# Inkling-2 Mini packed routed experts

Scope: the exact external Unsloth `Inkling-2-Mini-UD-Q4_K_XL.gguf` that Strata v0.2.38 lists, at provider revision `8078d149286eec7193795413b9e0643da6d11fa1` (17,629,760,736 bytes). This is the shared Rust engine's second real Strata family, not a first-party Strata run. The former title label "Drop 19" named the 2026-12-22 slice that introduced this GGUF binding and expert proof (commit `c6e44992c2b6aafbca5fbcc030eeb73390097993`); the repository keeps no numbered drop ledger, so this document uses no drop label.

Observed (independent `gguf` reader, exact 32 MiB prefix, SHA `4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad`): architecture `inkling2_loop`, 24 physical layers (loop 6 to 18 times three), 744 tensors, 518 F32, 154 Q8_0, 32 BF16 and 40 NVFP4. Despite the filename, routed experts are NVFP4 with per-expert F32 scales.

Verified: all 744 descriptors match the independent reader; a complete layer-0 routed transform (router, bias-corrected top-8 selection, uncorrected-sigmoid weights scaled by 8, folded gate/up, SiTU activation, down, scales, ascending scatter) on a controlled activation matches an FP64 NumPy reference built from 20 SHA-pinned payload ranges (37,012,992 bytes). Max output error 7.2e-6. Unpinned reads fail.

Not verified: tokenizer, embeddings, attention, short convolutions, attention residuals, loop controllers, KV state, full logits, any generation, native `.strata`, the Strata runner, the Q8_0 kernel path, GPU or CUDA. The input is not a model activation.

Run: `scripts/check-inkling2-moe.sh` (network, about 37 MB).
