# Qwen3.6 numerical tolerance table

Required tracked artifact. Every numerical "matches an oracle" requirement in the qwen36 change packages cites this file by path and revision. A gate with no approved value here is recorded NOT_RUN — the blocker is the absent tolerance, owner `rustilio maintainers`, expiry `2027-01-25` (D-8 settlement); a test constant, drop report or observed error never stands in for an approved tolerance, and no tolerance is invented.

Revision: `2026-12-25a`.

| Gate | Owning capability | Independent oracle | Approved tolerance | Disposition |
| --- | --- | --- | --- | --- |
| Recurrent mixer output, state and convolution history; attention output and cached rows | qwen36-operators | FP64 NumPy over verified packed ranges | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| First-block norms, mixer, residual, router and MoE values | qwen36-block | FP64 NumPy complete-prefix reference | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| Four-block boundaries, state samples and KV rows | qwen36-prefix | FP64 NumPy whole-sequence reference | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| Dequantized rows and prepared projections | qwen36-gguf-probe | GGUF plus NumPy FP64 | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| Router logits, route weights, shared gate and FFN output | qwen36-gguf-probe | FP64 NumPy | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| All-40-layer hidden state and final normalization | qwen36-streamed-base | FP64 NumPy | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| Full vocabulary logits | qwen36-vocab | FP64 NumPy over the packed head | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| File-backed output equals resident execution | qwen36-memory | the resident oracle gates above | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| Chat continuation logits and decoded bytes | qwen36-chat-generation | FP64 NumPy with independent token selection | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |
| Raw greedy continuation tokens and stop reasons | qwen36-generation | FP64 NumPy recursive generation | none approved | NOT_RUN (owner `rustilio maintainers`, expiry `2027-01-25`, D-8) |

Existing in-tree test thresholds, such as the per-field absolute array and relative term in `tests/gguf.rs`, are informational measurements of current checks. They are not approved tolerances and SHALL NOT be cited as one.
