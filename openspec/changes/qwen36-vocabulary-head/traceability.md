# Traceability

- Bounded packed head, raw tokenizer and exact greedy rule: `src/qwen36_head.rs`, `src/qwen36_tokenizer.rs`, and shared `greedy_id`.
- Independent vocabulary scores, official tokenizer identity and proofs: `scripts/check-qwen36-head.sh`, `scripts/qwen36-head-oracle.py` and `scripts/qwen36-head-ranges.tsv`.
- Actual late-head range denial and exact base state rollback: opt-in GGUF vocabulary test. External DevGate and RedEye should consume local numerical evidence separately; no central pass inferred.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Verified real packed head on a raw Qwen3.6 prefix | [01-real-vocabulary.md](sprints/01-real-vocabulary.md) | `src/qwen36_head.rs`, `src/qwen36_tokenizer.rs`, `scripts/check-qwen36-head.sh` and the head oracle over pinned ranges; opt-in GGUF vocabulary case | external DevGate and RedEye review open; no central pass is inferred from local numerical evidence |
