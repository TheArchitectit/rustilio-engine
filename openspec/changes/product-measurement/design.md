# Design — product measurement

## Decision
Freeze two contracts before execution: a **measurement contract** (what a comparable result is) and a **resource contract** (what may be allocated). The first prevents post-hoc benchmarks; the second prevents silent overcommit. Both stay model-agnostic; family adapters supply identity and graph-state terms.

## Measurement contract
- A **cell key** is written before the run: model identity and physical files, tensor-level quant, graph family, context, slot/batch, feature state (speculation, KV type, tier policy), backend/device, page state, build and input hashes, baseline, target, sample plan, stop rule and quality gate.
- A **run manifest** records the command and those fields before the first sample; a result whose key or manifest differs is non-comparable.
- **Cold and warm page states are distinct cells.** Warm reuse is not a free speedup; a cold result is not a sustained result.
- **Prefill rate, TTFT and decode rate are distinct.** Decode uses actual generated tokens, never the requested maximum; a reasoning model that emits no answer is not a fast answer.
- **Percentiles carry n.** A band from fewer than the declared samples is underpowered; a median from a different n is not quoted beside it.
- **Quality gates run per model and quant against an independent oracle** and are reported separately; draft acceptance and throughput are never quality evidence.

## Resource contract
For each tier (GPU, RAM, SSD), `budget = usable_capacity - reserves` and `demand = weights + state + scratch + read_ahead + outputs + safety`. Usable capacity is observed, not nameplate. Demand is recomputed at each declared long-context step, not once at a head value.
- **Storage identity is not residency.** Three hardlinks give Qwen4 one backing file, not three logical accesses. Count actual references, separate virtual mappings from resident pages, and charge every live copy (including host staging and device replicas). For each physical pool, take the peak of simultaneous demand across all users, including CPU/GPU sharing and concurrent sessions. Deduct shared pages only with evidence; never add overlapping capacities.
- **State terms are graph-specific:** KV for attention, recurrent/SSM, sliding-window, repeat-entry or engram, and nextn/draft state. A dense-KV model is not a template for a hybrid.
- **Closure is fail-closed.** If a term is unknown or demand exceeds a budget at any step, the plan is refused before allocation, naming tier, step and limiting term. No silent spill, quant change, context cut or partial model.
- **Counters** report physical and logical bytes per tier, bytes read, bank/page hits and misses, peak and steady occupancy, and the observation point. Ambiguous values are flagged, never replaced by the favorable number.

## Workload basis (design inputs, not support)
| Role | Owned candidate | What it forces |
| --- | --- | --- |
| Daily tool/long context | Qwen4-35B-A3B: 38.58 GB one GGUF, three hardlinks, hybrid 8/256 experts, 30 SSM blocks, embedded nextn | hardlink dedupe, recurrent + KV state, route locality, speculation accounting |
| Second graph | Muse Glimmer 30B dense mixed quants, or Inkling-2-Mini loop/SWA GGUF + native | mixed quant operators, windowed/loop state, second container |
| Small hybrid | Ling 8.41 GB Q8, 8/128 experts | one-tier routing placement |
| Calibration | Qwen3.8 2B Q6_K | early token/logit/EOS feedback |
| Beyond memory | Flash-Next ~94 GB (10/512 mixed types), DeepSeek 116.84 GB (6/384) | fail-before-allocation; partial 2/5 is a separate reject |
| Historical only | Qwen3.6 35B UD-Q4_K_XL not found and not required; the owned 27B is a different model | no substitution or inferred cell |

Header and file metadata are not proof of completeness, fit, pairing or usable context. Cells use owned, complete sets only; a partial set is a separate reject case.

## Interfaces and tradeoffs
Proposed names, no code: `MeasurementCell`, `RunManifest`, `ResourcePlan` with `Budget`, `Demand`, `Closure`, `LimitingTerm`, and `CounterSnapshot`. Pre-registration may reject runs that would fit after eviction; accepted to keep the contract honest. Hardlink-aware accounting depends on P1.1 identity. Physical counters can overstate shared page cache; the ambiguity is recorded. No measurement, model read, device action or loader support exists here, and no negative path is exercised on a device.
