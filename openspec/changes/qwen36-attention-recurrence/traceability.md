# Traceability

- Stateful recurrence and causal attention: `src/qwen36_operators.rs`, `scripts/check-qwen36-operators.sh` and `scripts/qwen36-operators-oracle.py`.
- Independent FP64 comparison and per-request state: `tests/gguf.rs` `real_qwen36_stateful_mixers_match_independent_oracle` over the pinned prefix and tensor-range pins verified by the gate script.
- Rejection and rollback cases: the same gate, with wrong mixer/layer input, non-finite or wrong-size values, capacity rejection and an injected final projection failure.
- Numerical acceptance: governed by the tracked tolerance table cited by the capability spec; no approved value currently exists.
- Local report: `docs/qa/2026-12-22-qwen36-operators.md`. Central review and external numerical review remain open; component results support no generation, full-block, GPU or performance claim.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Stateful Qwen3.6 CPU components | not in a sprint plan | `src/qwen36_operators.rs`, `scripts/check-qwen36-operators.sh`, `scripts/qwen36-operators-oracle.py`; opt-in `tests/gguf.rs` case | no approved tolerance value; external numerical review open; component results support no generation, full-block, GPU or performance claim |
