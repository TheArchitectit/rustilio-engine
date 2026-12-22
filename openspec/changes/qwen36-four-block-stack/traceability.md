# Traceability

- Packed prefix and exact routes: `scripts/check-qwen36-stack.sh` and `scripts/qwen36-stack-oracle.py`.
- Late failure and state isolation: opt-in stack test, removes a verified block-3 expert span and checks all resident state.
- Local report: `docs/qa/2026-12-22-qwen36-stack.md`. External review remains open until the case is run in its own environment.
