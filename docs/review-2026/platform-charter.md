# RUSTILIO platform charter (review-2026)

**Status:** product charter / planning document. Baseline tree `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; citations are repo-relative reads at that commit. Documentation only — no implementation, sign-off, hardware or model runs. Not a release claim, feature list, or support matrix. **Audience:** the owner and any planning agent; it fixes what the project *is* so scope, workload classes and gates stop being re-derived from whatever prototype is green. **Evidence labels** (inline): *explicit* — pinned doc says it; *prototype* — artifact proving a slice only; *proposal* — planning decision here, not yet a tree fact; *contradiction* — pinned statements in tension; *hypothesis* — unproven claim. `parity` = `docs/parity/strata-v0.2.38.md`.

---

## 1. The charter in one paragraph

RUSTILIO is an **independent, model-agnostic Rust inference engine**. It owns **inference**: model execution, token selection, **model-local scheduling**, adapters, shared operators and backend contracts, and **placement** of weights/state/compute across GPU, RAM and SSD within a run. **Serving is part of its scope, not another project's**: the engine serves one request at a time today, and parity rows **INF-07** (serving/scheduling) and **API-01/02** are engine workstreams. Cross-model policy is *not* here: request routing and model cascades are **rad-gateway**, agent orchestration is **RADICAL** (`README.md:8`, `docs/architecture.md:13`). Models are inputs to a shared operator/backend contract, not the product. The platform succeeds when a **workload class** (footprint vs hardware envelope at a context length) is met with measured placement, capacity accounting and tiering, whatever family fills the slot.

## 2. The name, read literally

**R**ust **U**nified **S**erving and **T**ensor **I**nference **L**ayer with **I**nterchangeable **O**perators (`README.md:2`).

| Promise | Scope | Evidence |
| --- | --- | --- |
| Rust | One independent Rust engine, clean-room from observed behavior | `README.md:4`, `docs/architecture.md:5` |
| Serving | Engine serving: single request now; parallel serving, scheduling, fit/reject limits, multi-GPU roles are parity scope (INF-07; API-01/02). Cross-model routing/cascades are rad-gateway's, not "serving" here | `docs/architecture.md:13`, parity `:19,23,24` |
| Tensor inference | Model execution and placement of weights/state/compute within a run | `docs/architecture.md:7,13` |
| Interchangeable operators | Shared operator + backend contract; layout, template, graph state stay in the adapter | parity `:52` |

The explicit purpose is a **placement-aware operator execution platform that serves its own runs** — not a chat app, a multi-model gateway, or a loader for one family.

## 3. Present prototype vs product

Today's tree is a **serial prototype**, and that is its honest label, not the platform.

- **Prototype now:** one synchronous request at a time; the runtime validates a prompt, owns the greedy loop and EOS/limits/ties, and serves only a serial loopback API (`src/local_chat_api/`) with no scheduler or cache allocator (`docs/architecture.md:15`; parity INF-07: "serial loop and independent interleavable test sessions only"). Evidence is three integer fixtures, a CPU SmolLM2 path, and bounded CPU Qwen3.6/Inkling slices; the CUDA fixture compiles/assembles but has no device-model run (`README.md:10,50-53`).
- **Product target:** a workload class met on owned hardware with a written memory plan, measured resident/active/KV/state bytes, honored placement and proved read-ahead (Sec.7). Serving beyond one-at-a-time, scheduling, API and app/control surfaces are **parity workstreams** built and gated later — not shipped, not "done" because a prototype slice is green.

Rule: a green prototype proves a seam or oracle, never a product capability, support claim, or release gate.

## 4. Contradictions to resolve on purpose

- **C1 — "Serving" is engine serving, not gateway routing.** The name promises Serving (`README.md:2`); the pinned scope keeps the loop serial *today* (`docs/architecture.md:15`) and gives cross-model routing/cascades to rad-gateway (`:13`). *Resolution:* the engine owns single-request serving now plus parallel serving/scheduling (INF-07) and API (API-01/02) as in-scope workstreams; delegate only multi-model policy, never serving, to rad-gateway. Do not read "Serving" as "serving tensors to a scheduler" — no such tensor-scheduler concept exists; "Serving" is the engine's own serving/scheduling scope.
- **C2 — Model-agnostic operators vs per-family pull.** Per-family modules (`src/inkling2/`, `src/qwen36_*.rs`, `src/strata_native_index/`) are admissible only if they feed shared operators/contracts reusable by another family, or prove a required operator. Model-specific scheduling, caching or placement logic violates the boundary (parity `:52`).
- **C3 — Parity vs independence.** Parity is behavioral per cell, never a structural clone of the reference runtime (parity `:52`, ordering rules).
- **C4 — Efficiency goal vs non-claim.** `README.md:6` and `docs/architecture.md:7` name the goal and, in the same breath, call tiering/read-ahead/offload/splitting roadmap, not shipped (`docs/architecture.md:9`); no PERF cell is closed (parity `:31`). Efficiency is the declared, unproven reason to exist; gate it by measurement (Sec.7), not by operators.

## 5. Architecture boundaries

**Own it:** request validation, greedy/decode loop, EOS/limits/ties, sessions/state, **model-local scheduling and fit/reject limits**, adapters, operators, backend contracts, **all placement of weights/state/compute across tiers and devices within a run**, and the **serving/API surfaces** parity owns (INF-07; API-01/02). `src/local_chat_api/` begins this; it is not a foreign service. **Refuse it:** request routing, model cascades, delegation to external models (`README.md:8`) → **rad-gateway**; agent orchestration → **RADICAL**.

**Future separate surfaces — in parity scope, not external projects, not ignored:** APP-01..03 (desktop/web chat, agent/MCP, vision) and CTL-01..03 (terminal/TUI, hardware/fit probes, packages/update), staged after engine and API, never engine primitives (parity `:52` "product parity includes user-visible control/API/UI/installer behaviors"; `:57` "local serving … terminal lifecycle, desktop/web UI"). Serving checks may exercise the engine interface but must not pull gateway policy or orchestration inward (`docs/architecture.md:25`).

## 6. Capacity, placement and read-ahead — the product surface

Parity INF rows encode the roadmap; the charter promotes three to *defining* requirements (proposal): **INF-05** dense/MoE placement across GPU/RAM/SSD — planner assigns weights/experts/state to tiers, bounded memory, real overflow/recovery, no silent precision change (parity `:17`); **INF-04** long context, cache reuse, quantized KV — KV/state residency, cached/uncached equivalence, no cross-request leak (parity `:16`); **INF-07** parallel serving, scheduling, multi-GPU roles — in-scope engine scheduling and split execution (`docs/architecture.md:7`; parity `:19`).

Ground these in the **owned portfolio**, not an unowned prototype pin: `docs/review-2026/local-models.md` derives W1–W6 (dense fit, MoE isolation, hybrid recurrent+MoE, long-context dense + speculative sidecar + projector, SSD-streaming giant, native-container graph) from header-coverage owned sets, not from anything proven runnable. The placement/residency planner — GPU-resident vs RAM-paged vs SSD-streamed vs read-ahead — is the load-bearing subsystem that does not exist yet; residency today is one linear pipeline with no memory planner by design (`openspec/changes/session-resident-activations/design.md`).

## 7. Workload-led release criteria (model-agnostic; proposal)

Gates key to workload classes — `(footprint vs envelope, context length, precision policy)` — and cite **only header-coverage complete owned sets** (`local-models.md` Sec.2 families, Sec.4 completeness state), where *complete* means shard and tensor counts agree, never that weights were read or that a set runs. Selected by coverage and workload, never by family brand or prototype status. No gate may rest on an unowned checkpoint; the unowned Qwen3.6-35B pin is a bounded CPU oracle, never a release path.

| Class | Anchored to (owned, header-coverage complete) | Forces |
| --- | --- | --- |
| W1 dense fit | Compact Qwen3, ~0.6–2.5 GB | correctness, real EOS, KV baseline |
| W2 MoE isolation | Ling-3.0-tiny Q8_0, 8.41 GB | routed-expert placement without tiering |
| W3 hybrid GPU+RAM | Qwen4 35B-A3B, 38.58 GB single file | active/resident accounting, expert read-ahead |
| W4 long-context + sidecars | Muse 1.5 30B IQ2_XS (8.71 or 11.51 GB) + dflash drafter + projector | KV policy, projector budget, co-residency only where a manifest proves pairing |
| W5 SSD-streaming | DeepSeek-V4.1-Flash 3-shard IQ1_S, 116.84 GB (no `engram_embd` tables; manifest required); Flash-Next 3-shard set, 94.5/93.9 GB mixed-type | read-ahead, admission, split execution |
| W6 native container | Inkling-2-Mini native STRATA 19.37 GB + GGUF twin 16.53 GB | opaque container, loop/SWA graph |

Qwen3.6 27B is an owned SSM+attention hybrid, not a dense-fit anchor and not necessarily fitting the target envelope; it is not a W1 gate.

Per class, all must hold or it is not "released": (1) **admissible + accounted** — written plan, measured resident/active/KV/state bytes, not extrapolated from a sparse carrier; (2) **placement honored** — declared tier, exercised overflow/recovery, no silent precision change (INF-05); (3) **read-ahead proved** — a paired read-ahead on/off within the same cache state; a cold/warm pair alone is not a control, so without the on/off pair the cell is labelled non-comparative; (4) **deterministic output** — exact deterministic same-artifact tokens/stops/EOS against an independent reference and finite teacher-forced logits under predeclared tolerances (INF-01/02), not a cap-only stop; (5) **isolation + cancellation** — no cross-session leak, clean mid-compute cancel (INF-07); (6) **device gate if GPU** — real-device parity to the independent oracle, no silent CPU fallback (`README.md` CUDA section). PERF-01 claims use paired identical model/quant/backend/settings/hardware with raw samples; one-sided numbers stay non-comparative. A gate is earned per class by *some* adapter and does not transfer to a family.

Open questions to settle before tiering code (proposal): planner in-runtime vs separate; tier boundary bytes vs computation; read-ahead predictor and granularity (expert/block/KV-page/sidecar); the split-execution vs rad-gateway line.

## 8. Immediate actions (planning only, no implementation)

1. **Adopt this charter as the scope lens**; treat Sec.4 contradictions and Sec.3's prototype rule as review criteria, not suggestions.
2. **Pin workload classes (Sec.7) to header-coverage complete owned sets** in `local-models.md`; no model name in a gate unless owned and header-coverage complete (shard/tensor counts consistent), and never assume it runs.
3. **Write the placement/residency-planner contract** (last Sec.7 paragraph) as an OpenSpec change *before* tiering code, keeping adapter specifics out of the planner.
4. **Reframe per-family modules** against Sec.4/C2: each cites the shared operator it feeds, or is labelled oracle-only.
5. **Fold Sec.7 gates into** the `docs/review-2026/gaps.md` phase map (P3 product-measurement, P4 product-efficiency/residency, P6 product-release) so register and charter agree; do not duplicate rows.

## 9. Evidence index (baseline `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`)

- Identity/boundaries: `README.md:2,4,6,8`; `docs/architecture.md:5,7,9,13,15,25,27`.
- Parity scope incl serving/API/app/control: `docs/parity/strata-v0.2.38.md:16,17,19,23-30,52,57`.
- Operator/backend decomposition: `openspec/changes/strata-parity-baseline/design.md` (one Rust request engine, shared backend contracts; scope-creep risk line).
- Residency seam: `openspec/changes/session-resident-activations/design.md`.
- Prototype vs capability / device honesty: `docs/claude-code.md`; `README.md` CUDA section; `docs/qwen36-*.md`, `docs/inkling2-*.md`.
- Owned portfolio: `docs/review-2026/local-models.md`; companions `gaps.md`, `legacy-crosswalk.md`, `snapshots/`.
