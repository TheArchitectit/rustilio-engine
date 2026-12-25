# P2.1 — text contract

Entry and dependencies: P0 baseline, P1.1 artifact identity, P1.2 immutable model/request state and the P3.2a admission/resource contract are recorded. Owner role: request-contract writer. Reviewer role: independent protocol auditor in a separate session. Effort: 4 writer-days. Rollback: drop this sub-sprint's contract and test changes; the existing bounded HTTP surface is unchanged.

Observable pass: one shared corpus renders, stops and fails as declared on the primary Qwen4 35B-A3B contract, the second graph (Muse Glimmer 30B dense or Inkling-2-Mini) and the Qwen3.8 2B Q6_K calibration pack, with independent template/token/stop oracle agreement and equal normalized JSON/SSE results.

Stop: any control marker in answer text, any reasoning or tool event the pack did not declare, a contract inferred from a family name or header, a transport disagreement, or an unqualified SDK treated as supported. Record and stop.

## P2.1a — pack-scoped contract and fixtures

Deliverables: the versioned contract schema; pinned contracts for the primary, second graph and calibration packs; the shared malformed-input corpus; the independent render/token/stop oracle; complete and malformed tool-dialect fixtures.

Tests: exact rendered prompts and special IDs; EOS and decoded-text stop matching with held-back prefixes; thinking-off marker leakage; complete tool call plus result round-trip; split, truncated and schema-invalid tool JSON; unknown fields, bad roles, unsupported content types, oversized bodies and invalid budgets; header-only packs rejected as unidentified.

## P2.1b — differential transports and declared limits

Deliverables: the canonical event model; the normalized JSON/SSE corpus; the versioned limits manifest (routes, HTTP version, body bound, model IDs, context/output bounds, field and status classes); the pinned OpenAI Python, OpenAI JavaScript and Anthropic matrix; pre-stream and post-partial failure cases.

Tests: one corpus through both transports; normalized content, usage, finish and request identity; exactly one SSE terminal marker; no success after error or disconnect; manifest-conforming and over-limit SDK requests; documented status class for each rejection.

Evidence: a QA note with pinned pack identity, template and tokenizer revisions, raw outputs, oracle hashes, matrix results and the reviewed head. No model, SDK or credential bytes are stored.
