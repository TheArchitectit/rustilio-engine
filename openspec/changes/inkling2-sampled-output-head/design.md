## Context

The pinned CPU runner combines four completed depth-block snapshots with the current state, then applies output RMS norm and scores the unpadded vocabulary. The actual coda is not available here.

## Decisions

Reuse the existing GGUF row reader and backend matrix operation. Bind exact tensor geometry and relevant metadata, reject bad spans before reads, and keep only one bounded weight tile in memory. Mirror the non-compact CPU importer by converting decoded Q8_0 weights to BF16 before scoring. Keep test inputs controlled and record their provenance. Never report sampled rows as a full-vocabulary pass.
