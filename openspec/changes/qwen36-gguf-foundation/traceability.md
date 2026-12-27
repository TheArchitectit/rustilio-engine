# Trace and promotion limits

| Requirement | Source/test | Risk and gate |
| --- | --- | --- |
| Exact pack and bounded index | Tagged setup and HF pack/rights in `docs/qwen36-gguf.md`; `src/gguf.rs`; GGUF/NumPy oracle | All tensor shapes, lengths, types and offsets; validate limits and reject malformed descriptors before payload reads |
| Mixed-precision rows | `tests/gguf.rs`, `scripts/check-qwen36-gguf.sh` | Genuine hashed ranges only; six stored types, two prepared projection inputs each |
| Block-0 routed and shared FFN | `src/qwen36.rs`, pinned independent reference semantics, GGUF+NumPy FP64 oracle | Check full route and output, normalized weights and no sparse holes; one supplied vector does not show a full token, layer or model |
| RedEye and DevGate | Checked local logs and exact tip only for now | AI review lane, not Roger. RedEye extension must bind pack/byte ranges, proof bounds and source commit; central gate must not infer whole-model proof from a verified operator. |

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Bounded GGUF index inspection | [01-real-range-to-operator.md](sprints/01-real-range-to-operator.md) | `src/gguf.rs`; independent GGUF/NumPy oracle; `scripts/check-qwen36-gguf.sh` | index/header evidence only; full-file identity and whole-model completeness unproven |
| Checked common-backend projection | [01-real-range-to-operator.md](sprints/01-real-range-to-operator.md) | `src/qwen36.rs`; `tests/gguf.rs`; GGUF+NumPy FP64 oracle | genuine hashed ranges only; one supplied vector is not a full token, layer or model proof |
| Exact routed and shared FFN behavior | [01-real-range-to-operator.md](sprints/01-real-range-to-operator.md) | `src/qwen36.rs`; pinned independent reference semantics and FP64 oracle | the tracked tolerance table has no approved value; one supplied vector does not show a full token, layer or model |
| Tracked numerical tolerances | [01-real-range-to-operator.md](sprints/01-real-range-to-operator.md) | `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a` | no approved value exists; every numeric gate stays BLOCKED: architect input |
