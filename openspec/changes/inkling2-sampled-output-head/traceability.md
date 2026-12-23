# Traceability

| Scope | Reference | Check |
| --- | --- | --- |
| INF-01 output depth | Pinned `inkling2_loop.cpp` and `ink_cpu_backend.cpp` | Five depth inputs across five controlled positions, compare mix weights and both hidden rows. |
| INF-03 packed output | Pinned external GGUF and `ink_gguf_loader.h` CPU import | Independently decode 13 actual Q8_0 rows, pre-round to BF16, compare ordinary and saturated scores, and reject padded rows. |
| Excluded | Full coda and vocabulary, devices, runtime and generation | No changes to previous gates or delivery scope. |
