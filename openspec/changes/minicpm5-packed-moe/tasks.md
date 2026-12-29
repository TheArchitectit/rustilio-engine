## 1. Pinned MiniCPM5 GGUF slice

- [ ] Resolve the exact provider pin (repo commit, file, byte count, LFS digest) and prove bounded header retrieval.
- [ ] Bind the full real descriptor list through checked GGUF v3 parsing and test malformed layouts.
- [ ] Implement the layer-one routed transform over the separate Q4_K gate/up and Q6_K down expert spans through the shared backend.
- [ ] Match real pinned ranges against the independent stdlib reader; reject unavailable ranges and non-finite values.
- [ ] Verify cumulative clean-main import and run local regressions.
