# Traceability

| Scope | Reference | Check |
| --- | --- | --- |
| INF-01 controlled head | Pinned `ink_cpu_backend.cpp` unembed and softcap | Both full score vectors, exact greedy IDs and explicit last-tile failure. |
| INF-03 exact packed ranges | Provider GGUF, pinned non-compact CPU conversion | Reload 49 exact ranges, compare each digest and validate all unpadded row geometry. |
| Excluded | Coda, runtime state changes, native end-to-end execution, devices | No changes to recurrence, existing held precision contract or release import gates. |
