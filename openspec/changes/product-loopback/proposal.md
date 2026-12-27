# Product loopback — P2

Proposed P2 child of `local-inference-2026`. Local serving is in scope; cross-model routing, cascades and agent orchestration are not.

## Why
The engine has a bounded loopback Chat Completions slice on the shared serial CPU runtime: JSON, live SSE, pinned SDK checks and a plain-text Anthropic route. It is narrow by design: one model, no tools, no reasoning output, no sampling, no stop strings, a serial handler and no cancellation during compute. That proves a wire seam, not daily use of a large owned model.

The models drive the contract. Candidate metadata for the primary daily tool and long-context pack is Qwen4 35B-A3B: one 38.58 GB GGUF, three hardlinks, hybrid 8/256 experts, SSM plus attention, and embedded nextn. A contrasting second graph is Muse Glimmer 30B dense (mixed quants) or Inkling-2-Mini (loop/SWA, GGUF and native). Ling 8.41 GB Q8 (8/128 hybrid) and the Qwen3.8 2B Q6_K graph are calibration candidates; a compact Qwen3 is a distinct candidate, not the calibration. Flash-Next (~94 GB, 10/512) and DeepSeek (116.84 GB, 6/384) are beyond-memory admission cases, not success targets. These are candidate header facts, not proof of completeness, fit, pairing or usable context; no historical Qwen3.6 UD-Q4_K_XL pack is assumed, and the actual 27B is a different model outside P2.

## What Changes
- Add the `text-contract` capability: pack-scoped template, tokenizer specials, stops/EOS, reasoning mode, structured tool dialect, malformed-input rules, JSON/SSE differential semantics and declared API/SDK limits.
- Add the `request-lifecycle` capability: one terminal outcome, isolated per-session state, observed cancellation, bounded admission, backpressure and a scheduler that fails before allocation.
- Define four gated sub-sprints. Once executed, they design, implement and test the pack-scoped contracts and the lifecycle path they gate, and they run live loopback inference where a gate needs it; the existing serial CPU loopback is a test-phase prototype and independent oracle only, while product serving runs on the GPU product path with no CPU serving backend or fallback; none claims support. Scope per the [sprint plan](sprint-plan.md) and its briefs ([01-text-contract](sprints/01-text-contract.md), [02-request-lifecycle](sprints/02-request-lifecycle.md)):
  - P2.1a runs no model: pinned pack contracts, renders, stop fixtures, the independent render/token/stop oracle, and the malformed-input and tool-dialect corpora.
  - P2.1b runs the loopback endpoint over one shared corpus in JSON and SSE with the pinned OpenAI Python, OpenAI JavaScript and Anthropic clients; the differential produces live generated answers (streaming text is flushed before the next decode), and the P2.1 observable pass requires equal normalized JSON/SSE results on the primary, second-graph and calibration packs.
  - P2.2a runs live inference on the primary graph and the second graph with two overlapping sessions, and exercises cancellation at admission, during prefill, between decodes and during a failed write.
  - P2.2b runs live serving under queue and per-tier budget bounds: reject before allocation, refuse beyond-memory packs, and show that the next request succeeds after overload, failure and cancellation.

## Impact
Documentation, specs and a sprint route only. No runtime, loader, model, driver or dependency change, and no download or acquisition. Existing loopback evidence keeps its current scope and is not relabeled. Product surfaces outside loopback serving stay in later packages.
