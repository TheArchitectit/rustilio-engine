# Trace and promotion limits

| Requirement | Source/test | Risk and gate |
| --- | --- | --- |
| Exact pack and bounded index | Tagged setup and HF pack/rights in `docs/qwen36-gguf.md`; `src/gguf.rs`; GGUF/NumPy oracle | All tensor shapes, lengths, types and offsets; validate limits and reject malformed descriptors before payload reads |
| Mixed-precision rows | `tests/gguf.rs`, `scripts/check-qwen36-gguf.sh` | Genuine hashed ranges only; six stored types, two prepared projection inputs each |
| Block-0 routed and shared FFN | `src/qwen36.rs`, pinned independent reference semantics, GGUF+NumPy FP64 oracle | Check full route and output, normalized weights and no sparse holes; one supplied vector does not show a full token, layer or model |
| RedEye and DevGate | Checked local logs and exact tip only for now | AI review lane, not Roger. RedEye extension must bind pack/byte ranges, proof bounds and source commit; central gate must not infer whole-model proof from a verified operator. |
