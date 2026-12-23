# Traceability

| Scope | Evidence | Acceptance |
| --- | --- | --- |
| INF-02 / typed text framing | Actual first-party/packed template and pinned Strata fixture; `terminal/serve/frontend.py`; `terminal/serve/inkling_dialect.py`; no-tools branch of `terminal/serve/server.py` | Byte-exact independently rendered prompts; exact IDs for tested ordinary typed histories and named efforts |
| INF-02 / literal controls | Accepted raw tokenizer has separate ordinary encoding and deliberate controls, with all 60 control spellings enumerated | Literal content produces no new control IDs; expected ordinary IDs are independent |
| Typed-content preservation | Strata prompt finishing strips its private-use empty-thinking marker | RUSTILIO preserves the bytes and ordinary IDs in system, user and assistant messages without changing framing; this is not a parity case |
| Non-goals | Existing local Qwen routes and held Inkling numerical gate | Exact candidate remains separate; no proof of tool dialect, run, route, device, or release |
