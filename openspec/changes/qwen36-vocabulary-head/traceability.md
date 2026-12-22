# Traceability

- Bounded packed head, raw tokenizer and exact greedy rule: `src/qwen36_head.rs`, `src/qwen36_tokenizer.rs`, and shared `greedy_id`.
- Independent vocabulary scores, official tokenizer identity and proofs: `scripts/check-qwen36-head.sh`, `scripts/qwen36-head-oracle.py` and `scripts/qwen36-head-ranges.tsv`.
- Actual late-head range denial and exact base state rollback: opt-in GGUF vocabulary test. External DevGate and RedEye should consume local numerical evidence separately; no central pass inferred.
