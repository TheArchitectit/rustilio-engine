# Traceability

- Packed all-base execution: `src/qwen36_block.rs`, `scripts/check-qwen36-base.sh` and `tests/gguf.rs`.
- Independent cutoff, boundaries and final normalization: `scripts/qwen36-base-oracle.py`, exact digests in `scripts/qwen36-base-ranges.tsv`, and checks on the first two token positions.
- Actual range denial, prior-state comparison and retry: opt-in base decoder gate. External numerical review remains open, not inferred from local results.
