# Traceability

| Scope | Source | Evidence |
| --- | --- | --- |
| INF-02 / token-aware reasoning and content | Strata v0.2.38 `terminal/serve/inkling_dialect.py` raw typed dialect | Compare ordered per-token events from independently executed pinned dialect on actual vocabulary IDs. |
| UTF-8 and stopping | `terminal/serve/server_parts/core.py` incremental detokenizer, `inkling_kind.py` end IDs, `server.py` stop-before-feed | Feed split scalars, malformed byte sequences and real/literal stop markers, without starting a server. |
| RUSTILIO-only boundaries | Typed text adapter contract | Separate negative tests for invalid IDs, unsupported real tool controls, lookahead limits, life cycle and controls after pending UTF-8. |
| Out of scope | Inference, API, tools, budget and recurrence | No production path or held test changes; preserve all prior gates. |
