# Qwen3.6 numerical tolerance table

Required tracked artifact. Every numerical "matches an oracle" requirement in the qwen36 change packages cites this file by path and revision. A gate with no architect-approved value here is recorded NOT_RUN with `BLOCKED: architect input (see evidence-governance-addenda)`; a test constant, drop report or observed error never stands in for an approved tolerance.

Revision: `2026-12-25a`.

Requirement id: qwen36-gguf-foundation-04 (registered 2026-12-27).

| Gate | Owning capability | Independent oracle | Approved tolerance | Disposition |
| --- | --- | --- | --- | --- |
| Recurrent mixer output, state and convolution history; attention output and cached rows | qwen36-operators | FP64 NumPy over verified packed ranges | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| First-block norms, mixer, residual, router and MoE values | qwen36-block | FP64 NumPy complete-prefix reference | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| Four-block boundaries, state samples and KV rows | qwen36-prefix | FP64 NumPy whole-sequence reference | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| Dequantized rows and prepared projections | qwen36-gguf-probe | GGUF plus NumPy FP64 | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| Router logits, route weights, shared gate and FFN output | qwen36-gguf-probe | FP64 NumPy | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| All-40-layer hidden state and final normalization | qwen36-streamed-base | FP64 NumPy | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| Full vocabulary logits | qwen36-vocab | FP64 NumPy over the packed head | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| File-backed output equals resident execution | qwen36-memory | the resident oracle gates above | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| Chat continuation logits and decoded bytes | qwen36-chat-generation | FP64 NumPy with independent token selection | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |
| Raw greedy continuation tokens and stop reasons | qwen36-generation | FP64 NumPy recursive generation | BLOCKED: architect input (see evidence-governance-addenda) | NOT_RUN |

Existing in-tree test thresholds, such as the per-field absolute array and relative term in `tests/gguf.rs`, are informational measurements of current checks. They are not approved tolerances and SHALL NOT be cited as one.
