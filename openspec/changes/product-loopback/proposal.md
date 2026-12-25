# Product loopback — P2

Proposed P2 child of `local-inference-2026`. Local serving is in scope; cross-model routing, cascades and agent orchestration are not.

## Why
The engine has a bounded loopback Chat Completions slice on the shared serial CPU runtime: JSON, live SSE, pinned SDK checks and a plain-text Anthropic route. It is narrow by design: one model, no tools, no reasoning output, no sampling, no stop strings, a serial handler and no cancellation during compute. That proves a wire seam, not daily use of a large owned model.

The models drive the contract. Candidate metadata for the primary daily tool and long-context pack is Qwen4 35B-A3B: one 38.58 GB GGUF, three hardlinks, hybrid 8/256 experts, SSM plus attention, and embedded nextn. A contrasting second graph is Muse Glimmer 30B dense (mixed quants) or Inkling-2-Mini (loop/SWA, GGUF and native). Ling 8.41 GB Q8 (8/128 hybrid) and the Qwen3.8 2B Q6_K graph are calibration candidates; a compact Qwen3 is a distinct candidate, not the calibration. Flash-Next (~94 GB, 10/512) and DeepSeek (116.84 GB, 6/384) are beyond-memory admission cases, not success targets. These are candidate header facts, not proof of completeness, fit, pairing or usable context; no historical Qwen3.6 UD-Q4_K_XL pack is assumed, and the actual 27B is a different model outside P2.

## What Changes
- Add the `text-contract` capability: pack-scoped template, tokenizer specials, stops/EOS, reasoning mode, structured tool dialect, malformed-input rules, JSON/SSE differential semantics and declared API/SDK limits.
- Add the `request-lifecycle` capability: one terminal outcome, isolated per-session state, observed cancellation, bounded admission, backpressure and a scheduler that fails before allocation.
- Define four gated sub-sprints. They design and test contracts; they do not implement, run a model, touch a device or claim support.

## Impact
Documentation, specs and a sprint route only. No runtime, loader, model, driver or dependency change, and no download or acquisition. Existing loopback evidence keeps its current scope and is not relabeled. Product surfaces outside loopback serving stay in later packages.
