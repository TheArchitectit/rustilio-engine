# Design — product measurement

## Decision
Freeze two contracts before execution: a **measurement contract** (what a comparable result is) and a **resource contract** (what may be allocated). The first prevents post-hoc benchmarks; the second prevents silent overcommit. Both stay model-agnostic; family adapters supply identity and graph-state terms.

## Measurement contract
- A **cell key** is written before the run: model identity and physical files, tensor-level quant, graph family, context, slot/batch, feature state (speculation, KV type, tier policy), backend/device class, page state, build and input hashes, baseline reference, target, minimum sample count, stop rule and quality gate.
- A **run manifest** records the command and those fields before the first sample; a result whose key or manifest differs is non-comparable.
- **Cold and warm page states are distinct cells.** Cold is a page state produced by a documented page-cache drop method recorded in the cell; warm is a repeated prompt after a first full run. If the method cannot be recorded, the page state is `unknown` and is excluded from cold/warm claims. Warm reuse is not a free speedup; a cold result is not a sustained result.
- **Prefill rate, TTFT and decode rate are distinct.** Decode uses actual generated tokens, never the requested maximum; a reasoning model that emits no answer is not a fast answer. The observed stop reason is a required per-cell field; a token-cap stop invalidates the quality claim and the decode figure is labelled truncated. A conflicting `max_completion_tokens`/`max_tokens` pair is rejected by the server, and the cell records the single accepted cap (O-REV-6).
- **Percentiles carry n.** The minimum sample count is declared in the ledger before the run; a single sample is a smoke result and never performance evidence. A band from fewer than the declared samples is underpowered; a median from a different n is not quoted beside it. The numeric floor per cell class is BLOCKED: architect input (see evidence-governance-addenda).
- **The baseline reference is a reproduced same-cell measurement.** A reproduced upstream figure is labelled `reproduced upstream` and is never mixed with an in-house baseline without that label.
- **Quality gates run per model and quant against an independent oracle** and are reported separately; draft acceptance and throughput are never quality evidence.

## Resource contract
For each tier (GPU, RAM, SSD), `budget = usable_capacity - reserves` and `demand = weights + state + scratch + read_ahead + outputs + safety`. For a real measurement cell, usable capacity is observed, not nameplate. A docs-only exercise (P3.2a) uses labelled nameplate-plus-margin inputs, states the margin, and never claims observed capacity. Demand is peak physical resident bytes per pool at each declared long-context step, not once at a head value; logical referenced bytes are recorded separately and never substitute for demand. The weights term is each pool's physical resident weight bytes, meaning the resident portion of every backing-file copy and replica in that pool, not the apparent or on-disk size.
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

Header and file metadata are not proof of completeness, fit, pairing or usable context. Cells use owned, complete sets only; a partial set is a separate reject case. The 16 GiB Ada card is the product-qualification cell and the Pascal GP102 card is the research-control cell (G2); each records its own gate and neither is cross-credited (D-REV-3). The second graph is qualified twice on separate evidence: P5.2 owns the device-path cell and P6.2a owns the release-envelope CPU/runtime contract, with the P5.2 row `NOT_RUN` when no device claim exists (O-REV-1).

## Interfaces and tradeoffs
Proposed names, no code: `MeasurementCell`, `RunManifest`, `ResourcePlan` with `Budget`, `Demand`, `Closure`, `LimitingTerm`, and `CounterSnapshot`. Pre-registration may reject runs that would fit after eviction; accepted to keep the contract honest. Hardlink-aware accounting depends on P1.1 identity. Physical counters can overstate shared page cache; the ambiguity is recorded. No measurement, model read, device action or loader support exists here, and no negative path is exercised on a device. Cells name a device class, not a host, account or absolute path; operational detail lives in infra-info (D-REV-1). No cell rests on a test double: a double may prove only refusal, fail-closed or another negative path, never a measured result (D-REV-2). The review decisions that bind P3 are recorded in full in the product-evidence design.
