# Traceability

- Read-only planner: `rustilio-engine plan-qwen36 /path/to/pack.gguf`.
- Resident and file-backed prefix evidence: `scripts/check-qwen36-stack.sh` and the opt-in tests in `tests/gguf.rs`.
- Report and caveats: `docs/qa/2026-12-22-qwen36-memory.md`.

## Requirement rows

Rows added by the 2026-12-27 housekeeping wave. Requirement names are the exact `### Requirement:` headings. A pin that is not a repository commit is recorded as unverified.

| Requirement (exact heading) | Sprint / tasks | Evidence or test | Open gap |
| --- | --- | --- | --- |
| Exact indexed memory categories and bounded file-backed execution | [01-index-and-file-backed-prefix.md](sprints/01-index-and-file-backed-prefix.md) | `rustilio-engine plan-qwen36`; `scripts/check-qwen36-stack.sh`; opt-in `tests/gguf.rs` prefix cases | bounded prefix evidence, not complete-weight residency, GPU support or full-model performance |
