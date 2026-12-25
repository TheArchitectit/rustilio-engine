## 1. Checks

No sprint brief is tracked for this package; the checks below and `traceability.md` are its evidence record.

- [x] Pin real-pack shapes and compare GGUF and original-checkpoint head layouts.
- [x] Add the stateful mixer components using reusable prepared backend projections.
- [x] Compare real layer-0 recurrence and layer-3 attention against a separate FP64 oracle across two interleaved CPU sessions.
- [x] Verify wrong layer/layout, causal text prefix order, independent request state, invalid input, local capacity and injected final projection failure.
- [ ] Verify the cumulative handoff from a clean clone (receipt outside the tracked tip).
- [ ] Attach central DevGate and RedEye results when those checks can ingest pinned ranges and test logs.
