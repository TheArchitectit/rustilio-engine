## 1. Source and acceptance contract

- [x] Pin the upstream dialect, detokenizer, stop identities and actual packed vocabulary.
- [x] Write the supported subset and the explicit RUSTILIO-only safety boundaries.
- [ ] Obtain independent review of the exact candidate before accepting it.

## 2. Implementation and evidence

- [x] Use the pinned raw tokenizer and add the per-reply typed stream; no extra runtime.
- [x] Verify exact per-token events from the independent pinned implementation and test explicit non-parity invariants separately.
- [ ] Run strict spec and full local checks plus raw tokenizer, typed prompt, and output proofs in the clean isolated tree.
- [ ] Record source, gate evidence and rollback. Keep file promotion and the strict chained BF16 decision separate.
