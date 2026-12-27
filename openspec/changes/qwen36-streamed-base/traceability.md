# Traceability

- Packed all-base execution: `src/qwen36_block.rs`, `scripts/check-qwen36-base.sh` and `tests/gguf.rs`.
- Independent cutoff, boundaries and final normalization: `scripts/qwen36-base-oracle.py`, exact digests in `scripts/qwen36-base-ranges.tsv`, and checks on the first two token positions.
- Actual range denial, prior-state comparison and retry: opt-in base decoder gate. External numerical review remains open, not inferred from local results.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Verified file-backed CPU base decoder state evolution | [01-streamed-real-base.md](sprints/01-streamed-real-base.md) | `src/qwen36_block.rs`, `scripts/check-qwen36-base.sh`, `scripts/qwen36-base-oracle.py` and exact digests in the range table | external numerical review remains open; no generated-token, device or throughput claim |
