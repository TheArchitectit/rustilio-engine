# Traceability

| Scope | Reference | Check |
| --- | --- | --- |
| INF-01 block boundary | Pinned `ink_cpu_backend.cpp` and `inkling2_loop.cpp` | Explicit controlled current row becomes fourth bank snapshot; check four/five-state depth mixing and no additive residual at the boundary. |
| INF-05 packed layer | Pinned external GGUF, pinned loader shape and earlier independent calculations | Verify selected expert order, routing, post-convolutions and hidden row on five controlled causal positions. |
| Lifecycle | Shared Rust attention and short convolution staging | Fail final read, compare retry with uninterrupted execution and reject early malformed inputs. |
| Excluded | Real final-pass states, later coda, raw repeated K, serving and devices | No release or BF16 policy change. |
