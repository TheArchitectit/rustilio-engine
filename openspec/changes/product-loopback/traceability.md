# Traceability — product-loopback

Requirement names below are exact headings in the two specs. Evidence is planned unless marked baseline. No P2 requirement is satisfied at the current serial answer-only surface.

| Requirement | Sprint / tasks | Evidence or tests | Open gap |
| --- | --- | --- | --- |
| Pack-scoped text, stop and reasoning contract | P2.1a / 2.1a.1–2.1a.6 | Planned contract fixtures and independent render/token/stop oracle on Qwen4 35B-A3B and the second graph; baseline [local API](../../../docs/qwen36-local-api.md); P2.1a register [contracts](contracts/README.md), [evidence](evidence/p21a/00-summary.md) | No pack-scoped contract; current slice forces thinking off and one model |
| Structured tool dialect and malformed input | P2.1a / 2.1a.5, 2.1a.7; P2.1b / 2.1b.1, 2.1b.5 | Planned malformed corpus, typed tool fixtures, schema and split-JSON cases; baseline [SDK notes](../../../docs/qwen36-local-sdk.md); P2.1a register [contracts](contracts/README.md), [evidence](evidence/p21a/00-summary.md) | Tools are rejected today; no dialect or reasoning parser exists |
| Differential JSON and SSE semantics | P2.1b / 2.1b.1-2.1b.2, 2.1b.5 | Planned normalized corpus across both transports, including pre-stream and partial failure; baseline [live stream](../../../docs/qwen36-local-stream.md); P2.1b register [event model](contracts/event-model.v1.json), [corpus](contracts/transport-corpus.v1.json), [evidence](evidence/p21b/00-summary.md) | Stream was proven for text only, not against a shared JSON corpus |
| Declared API and client limits | P2.1b / 2.1b.3-2.1b.4 | Planned versioned limits manifest and pinned OpenAI/Anthropic client matrix; baseline [local API](../../../docs/qwen36-local-api.md); P2.1b register [limits](contracts/limits-manifest.v1.json), [clients](contracts/client-matrix.v1.json), [evidence](evidence/p21b/00-summary.md) | No published limits manifest; SDK matrix is narrow |
| One terminal outcome per request | P2.2a / 2.2a.1, 2.2a.4–2.2a.6 | Planned lifecycle tests for EOS, both limits, failure, cancel and disconnect; baseline [live stream](../../../docs/qwen36-local-stream.md) | Cancellation during CPU compute is unproved |
| Isolated per-session state | P2.2a / 2.2a.2–2.2a.3, 2.2a.6 | Planned interleaved A/B/A and two-graph session tests with independent outputs; baseline [architecture](../../../docs/architecture.md) | No overlap harness; second graph contract absent |
| Bounded admission and backpressure | P2.2b / 2.2b.1–2.2b.5 | Planned admission, queue-bound, slow-reader and beyond-memory reject tests; baseline [parity inventory](../../../docs/parity/strata-v0.2.38.md) INF-07/PERF-01 | Admission contract not yet declared by P3.2 |
| Host exposure is explicit, authenticated and bounded | P2.2c / 2.2c.1–2.2c.7 | Planned exposure scope (`allowlist`, `lan`, `tailnet`, `any`), credential and `Host`-allowlist cases, per-scope admission and refusal, and a single-use guest port-forward; baseline loopback bind and `Host` check in `src/local_chat_api.rs` | No exposed mode, scope resolver, credential handling, allowlist or host forward exists |

## Gaps carried forward

Real reasoning and tool dialects, a second-graph text contract, cancellation during compute, queue-bound behavior and actual overlap are all open. Blocked metadata (Flash-Next, DeepSeek) is used only to design rejection; no model is read or run here. Performance is not a P2 claim; P3.1 measurements repeat per available path. Draft/verifier parity and multi-device expansion stay in P6.2.
