## 1. Implement and verify the packed SWA slice

- [x] Identify exact tensors, folded coefficient convention and reference rounding boundaries.
- [x] Verify embeddings, causal K/V and output short-convolutions, relative attention, sink and gating on exact ranges.
- [x] Reject missing ranges and invalid inputs without advancing state.
- [x] Preserve prior suites and verify cumulative clean-main import.
