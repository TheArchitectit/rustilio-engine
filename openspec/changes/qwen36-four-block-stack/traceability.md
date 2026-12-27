# Traceability

- Packed prefix and exact routes: `scripts/check-qwen36-stack.sh` and `scripts/qwen36-stack-oracle.py`.
- Late failure and state isolation: opt-in stack test, removes a verified block-3 expert span and checks all resident state.
- Local report: `docs/qa/2026-12-22-qwen36-stack.md`. External review remains open until the case is run in its own environment.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Exact first four Qwen3.6 text decoder blocks | [01-four-block-prefix.md](sprints/01-four-block-prefix.md) | `scripts/check-qwen36-stack.sh` and `scripts/qwen36-stack-oracle.py`; opt-in stack case | the tracked tolerance table has no approved value (BLOCKED: architect input); external review open |
