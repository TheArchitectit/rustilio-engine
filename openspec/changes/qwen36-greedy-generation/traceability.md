# Traceability

- Generation-loop connection: `src/qwen36_generate.rs` and `src/qwen36_block.rs`, with the raw tokenizer in `src/qwen36_tokenizer.rs`.
- Independent recursive generation: `scripts/check-qwen36-greedy.sh`, `scripts/qwen36-greedy-oracle.py` and `scripts/qwen36-greedy-ranges.tsv`.
- Shared-loop, context stop and rollback cases: opt-in `tests/gguf.rs` cases `real_qwen36_raw_greedy_uses_shared_loop`, `real_qwen36_raw_greedy_stops_at_context` and `real_qwen36_raw_greedy_rolls_back`.
- Numerical acceptance: governed by the tracked tolerance table cited by the capability spec; no approved value currently exists.
- Stop-reason acceptance: NOT_RUN for real EOS. A forced shared-loop stop fixture covers the fail-closed boundary only.
- Local report: `docs/qa/2026-12-22-qwen36-greedy.md`. External review and full-file installation remain open.
