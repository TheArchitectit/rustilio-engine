# Design — product loopback

## Scope
One engine, one local endpoint family, one session per request. Model execution and placement stay here; routing to other models belongs to rad-gateway, agent orchestration to RADICAL. The contract is about what a local client observes, not about loader support for a family name.

## Request contract, per pack
A request contract is keyed by a pinned pack revision, not a family label or header. It declares tokenizer and special IDs, chat template and revision, EOS/stop set, context and output bounds, reasoning mode, tool dialect, and whether embedded nextn/MTP is verifier-only for this path. The primary candidate is Qwen4 35B-A3B; the second graph is Muse Glimmer 30B dense or Inkling-2-Mini. Calibration uses the Qwen3.8 2B Q6_K model. Header metadata can list a pack but cannot prove completeness, fit, a usable template or context; loader support is decided by P1.1, not by this contract.

Interfaces (design only): `RequestContract { pack, template_revision, specials, stops, reasoning_mode, tool_dialect }`, `ToolEvent { id, name, arguments }`, `StopReason { eos, stop_string, token_limit, context_limit, cancelled, error }`. A request declares mode; the server never infers reasoning or tools from unmarked text.

## Text semantics
Stops match decoded text with a held-back prefix, not raw bytes. Reasoning content is emitted only through a typed channel when the pack declares it; thinking-off requests must not leak markers. Tool calls are emitted only as complete, schema-valid typed events; split, truncated or invalid JSON is a terminal protocol error, never assistant text. Unknown fields are rejected rather than ignored. JSON and SSE share one canonical event sequence; JSON is its collapsed view. SSE has exactly one terminal marker and never a success finish after an error.

## Lifecycle and admission
Each request has one state path: received → validated → admitted → prefill → decode → terminal. The terminal outcome is exactly one of stopped, failed, cancelled or disconnected. The prepared model is immutable and shared; a session owns its KV/SSM/activation state and drops it on every terminal path. Two sessions may interleave on one prepared model; overlap is bounded, not an unbounded thread promise.

Cancellation is cooperative at decode boundaries and at observed writes. A CPU decode already in flight is not preempted; the contract states the bound (one decode step) and proves the next step does not run. Admission consumes the resource contract declared in P3.2a and fails before allocation: 400 malformed/unsupported, 404 unknown model, 413 body, 429 queue or declared-budget reject, 503 inference failure. Queue length, in-flight sessions, per-stream buffers and per-tier bytes are bounded. Beyond-memory or partial packs are rejected under policy, not attempted.

## Decisions and tradeoffs
- Strict rejection over silent coercion: fewer accepted requests, but no hidden behavior.
- Bounded serial fallback stays the default until the scheduler proves isolation and backpressure; the scheduler is not a throughput claim.
- One pack-scoped contract per graph, not a universal "OpenAI-compatible" claim.
- No speculative, driver or device work in P2; verifier-only drafting and expansion are separately gated (P6.2).
