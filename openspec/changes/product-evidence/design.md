# Design — product evidence

## Decisions

1. **The evidence tree is immutable.** The baseline is `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` (`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`). `258b785db9ba3a2cedd95996c3157655021e5675` (`258b785db9ba3a2cedd95996c3157655021e5675`) adds review snapshots only and is not a baseline. Historical package state, snapshots, branch tips and the uncommitted working tree are evidence with labels, never the pin. Rebaselining is a new dated ledger entry; it never overwrites the old one.
2. **Reference provenance is explicit.** Each external reference records source, revision, retrieval method and evidence label. Strata v0.2.38 is the product parity target; Basalt, llama.cpp and Ollama are secondary references. Publisher claims are leads, not reproduced facts.
3. **Manifest identity precedes workload claims.** A candidate row carries `(dev, ino, len, mtime/ctime, whole-file SHA-256 where available, header-coverage state)`, apparent size, declared geometry, aliases, unknown fields and admissibility. Hardlink aliases identify one backing file, not one allocation; a same-size different-inode asset requires separate verification.
4. **The workload contract declares targets first.** Fields: `workload_id`, candidate, graph class, footprint, context, precision, quality target, performance target, `declared_at`, evidence state. Quality covers exact deterministic tokens, stops and EOS against an independent same-artifact oracle, finite teacher-forced logits within predeclared tolerances, template and tool behavior, and vision only for projector-bearing families. Performance covers prefill, TTFT and decode percentiles plus measured resident, active, KV, state and IO bytes. An empty target means `NOT_RUN`; a target added after a result is invalid.
5. **Gates are tri-state.** A gate record carries `gate_id`, head, command or check, environment, result in `{PASS, FAIL, NOT_RUN}`, blocker, owner role, expiry of the blocker and evidence path. `BLOCKED` is a workflow status, not a gate value: a blocked gate is recorded `NOT_RUN` with blocker, owner role and expiry. There is no `SKIP`, no blank and no implied pass. `PASS` requires captured output at the recorded head; an audit verdict of PASS WITH FINDINGS is not a fourth gate state, and affected gates stay `FAIL` or `NOT_RUN`. Owner, blocker and expiry are never invented.
6. **Safety is an evidence constraint.** LLMs stay off. P0 performs no device or driver action, no negative test on a device, no model read or run and no download. Future hardware or live-model work needs separate authorization and is not implied here.

## Interfaces

Document contracts, not code: a ledger entry records pin, drift, references, snapshots and supersession; a manifest row records the identity tuple, coverage state (`complete candidate`, `header-coverage candidate`, `partial`, `absent`, `rejected`), design role and unknowns; a contract row records the targets above with `declared_at` before `result_at`; a gate record uses the tri-state schema, and the auditor reads artifacts rather than the writer's reasoning.

## Portfolio seed (design input)

| Candidate | Header/metadata seed | State | Design role |
| --- | --- | --- | --- |
| Qwen4 35B-A3B | 38.58 GB single GGUF, three hardlinks to one inode; 8/256 experts; SSM plus attention; embedded nextn | header-coverage candidate | primary daily tool and long-context workload |
| Muse Glimmer 30B | dense mixed-quant single-file variants; windowed attention | header-coverage candidate | second-graph candidate, dense long context |
| Inkling-2-Mini | GGUF 16.53 GB plus native 19.37 GB; 8/128; loop plus sliding-window attention | header-coverage candidate | second-graph candidate, native container |
| Ling 3.0 | 8.41 GB Q8_0; 8/128 hybrid | header-coverage candidate | small hybrid MoE isolator |
| Compact Qwen3 | 0.64 / 1.36 / 2.50 GB, separate dense candidates | header-coverage candidates | dense calibration |
| Qwen3.8 2B Q6_K | 1.61 GB hybrid | header-coverage candidate | hybrid calibration and oracle |
| Flash-Next | about 94 GB, two 3-shard sets, 10/512, mixed type | header-coverage candidate; beyond memory | tiering and read-ahead stress |
| DeepSeek V4.1 | 116.84 GB across three shards, 6/384; no `engram_embd` in those headers | manifest required; separate 2/5 tables rejected as a base | beyond-memory stress |

Header evidence is not proof of completeness, fit, pairing or usable context. Quant names are labels, not tensor-level verification. A compact Qwen3 model is a distinct header-coverage candidate and is not the Qwen3.8 2B Q6_K calibration artifact. The absent Qwen3.6 35B historical artifact is not required and is not admitted; a 27B asset is a different identity and needs its own row.

## Tradeoffs

- Strict pinning costs a rebase when work moves, and tri-state gates produce visible red and `NOT_RUN` rows; that is the price of not claiming unexecuted work.
- The manifest includes beyond-memory and partial sets, contracts declare targets before results, and no loader support or capability is implied; a candidate is a design input until identity, whole-file verification and a qualified run exist.
