## 1. Implementation and acceptance

- [x] Pin real checkpoint metadata and source digests.
- [x] Add checked CPU adapter, local acquisition and raw text CLI.
- [x] Run independent tokenizer, full-vocabulary logits and greedy reference comparisons.
- [x] Run the local release gate.
- [ ] Verify the cumulative archive against live remote main from a fresh authenticated clone (delivery evidence lives outside the commit).
- [ ] Route evidence to RedEye and central DevGate when available; without their evidence the parity program cannot be signed off.
