## Dependency order

- [x] Confirm the two full-block normalization/residual boundaries against the pinned model graphs.
- [x] Implement checked `PreparedDecoderBlock` and atomic step with the existing mixer and MoE.
- [x] Pin actual embedding rows and reference-selected expert ranges; execute the independent complete-block proof.
- [ ] Verify the local gates and reproduce from the new cumulative ZIP in a clean live clone.
- [ ] Record central DevGate and RedEye checks only once the numerical-case interface accepts the evidence.
