# Design

Bind the untied output matrix by its checked GGUF index; reject incomplete dimensions or invalid numerical values. Iterate packed rows via the shared CPU backend, never load the full FP32 head. Keep all finite logit values in physical vocab order. Use the ordinary engine greedy comparison so equal logits pick the lower token ID; do not apply sampling, masks, chat template or stop policy in this component.

Compose the language head with the pending base-layer transaction. The request commits only after its logits and greedy ID can be produced, even if the final vocabulary range fails. Do not repurpose the ordinary CLI or add untested generation. Error injection shall deny the final output tile after a prefix exists and compare prior state exactly before retry.

The independent oracle will derive terminal hidden rows from the prior full-base NumPy path and project the full packed head via independent GGUF dequantization and NumPy FP64. It will check complete numbered row coverage, expected ordered top tokens, and ranking margin. Separately run the pinned official tokenizer on a raw two-token prompt and compare IDs with the GGUF table. Tokenizer integration uses the mature tokenizer implementation; the Python binding does not imply an independent tokenizer algorithm. Verify exact artifact length and hash, no chat/template or added special token behavior beyond tested scope.

The range carrier is still incomplete even if every output matrix row is fetched. End-to-end logits for a teacher-forced prefix are different from a standalone whole-checkpoint install or feeding generated tokens back into all layers. No actual GPU or production claims from this proof.
