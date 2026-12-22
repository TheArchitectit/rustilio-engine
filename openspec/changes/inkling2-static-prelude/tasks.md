## 1. Prove actual packed static layers 0-4

- [x] Confirm the exact tensor layouts and depth-residual schedule.
- [x] Generalize the checked packed attention/MLP operators without adding another model runtime.
- [x] Compare actual exact-range values at the depth boundaries, including a causal rerun after a late denied read.
- [x] Verify the cumulative import and earlier proofs.
