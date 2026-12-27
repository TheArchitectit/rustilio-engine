# Specification to evidence

- Actual embedding and complete first block: `scripts/check-qwen36-block.sh`, `scripts/qwen36-block-oracle.py` and the opt-in block case in `tests/gguf.rs`.
- Checked shape and atomic failure: the same range gate, with a single denied selected expert span and a subsequent retry.
- Local gates, shipping status and remaining central review: `docs/qa/2026-12-22-qwen36-block.md` and the cumulative import receipt.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Complete recurrent decoder-block behavior | [01-first-layer.md](sprints/01-first-layer.md) | `scripts/check-qwen36-block.sh`, `scripts/qwen36-block-oracle.py`; opt-in block case in `tests/gguf.rs` | central review and cumulative import receipt open; no GPU or full-model claim |
