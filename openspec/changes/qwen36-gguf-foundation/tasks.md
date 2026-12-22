## 1. Pin, build and verify

- [x] Verify exact Strata release selection, independent model license, object identity, range support and feasible reference.
- [x] Inspect bounded GGUF v3 locally; validate all real descriptors and exercise malformed descriptors and row limits.
- [x] Decode real rows for each stored type and compare shared-backend outputs with the oracle.
- [x] Verify a complete block-0 MoE FFN evaluation using actual router, selected experts and shared expert tensors.
- [ ] Verify the cumulative handoff from a clean clone (the delivery receipt is outside the tracked tip).
- [ ] Attach a RedEye trace and central DevGate result when the program’s integration supports actual case logs and pinned ranges.
