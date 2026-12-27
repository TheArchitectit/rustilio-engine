# Traceability

- Generation-loop connection: `src/qwen36_generate.rs` and `src/qwen36_block.rs`, with the raw tokenizer in `src/qwen36_tokenizer.rs`.
- Independent recursive generation: `scripts/check-qwen36-greedy.sh`, `scripts/qwen36-greedy-oracle.py` and `scripts/qwen36-greedy-ranges.tsv`.
- Shared-loop, context stop and rollback cases: opt-in `tests/gguf.rs` cases `real_qwen36_raw_greedy_uses_shared_loop`, `real_qwen36_raw_greedy_stops_at_context` and `real_qwen36_raw_greedy_rolls_back`.
- Numerical acceptance: governed by the tracked tolerance table cited by the capability spec; no approved value currently exists.
- Stop-reason acceptance: NOT_RUN for real EOS. A forced shared-loop stop fixture covers the fail-closed boundary only.
- Local report: `docs/qa/2026-12-22-qwen36-greedy.md`. External review and full-file installation remain open.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Real raw-text Qwen3.6 shared generation | [01-real-greedy-continuation.md](sprints/01-real-greedy-continuation.md) | `src/qwen36_generate.rs`, `src/qwen36_block.rs` and `src/qwen36_tokenizer.rs`; `scripts/check-qwen36-greedy.sh` and oracle over `scripts/qwen36-greedy-ranges.tsv`; opt-in `tests/gguf.rs` cases | no approved tolerance value; real EOS NOT_RUN; external review and full-file installation open |
