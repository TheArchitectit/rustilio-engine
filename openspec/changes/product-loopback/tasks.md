# Tasks — product-loopback

- [ ] 2.1a.1 Declare the versioned pack-scoped contract schema and its rejection rules.
- [ ] 2.1a.2 Pin the primary Qwen4 35B-A3B template, specials, EOS/stop set and reasoning mode.
- [ ] 2.1a.3 Pin the second graph contract for Muse Glimmer 30B dense or Inkling-2-Mini.
- [ ] 2.1a.4 Pin the Qwen3.8 2B Q6_K calibration contract.
- [ ] 2.1a.5 Build the shared malformed-input corpus and expected rejection classes.
- [ ] 2.1a.6 Add the independent render/token/stop oracle for both graphs and calibration.
- [ ] 2.1a.7 Add complete and malformed tool-dialect fixtures with exact typed events.
- [ ] 2.1b.1 Define the canonical event model shared by JSON and SSE.
- [ ] 2.1b.2 Run one request corpus through both transports and normalize the comparison.
- [ ] 2.1b.3 Publish the versioned limits manifest: routes, HTTP version, body, model IDs, field and status classes.
- [ ] 2.1b.4 Qualify only pinned OpenAI Python, OpenAI JavaScript and Anthropic client versions.
- [ ] 2.1b.5 Add pre-stream and post-partial failure differential cases.
- [ ] 2.2a.1 Define the request state machine and its single terminal outcome.
- [ ] 2.2a.2 Prove per-session KV/SSM/activation ownership on the primary graph.
- [ ] 2.2a.3 Repeat isolation on the second graph and interleaved A/B/A sessions.
- [ ] 2.2a.4 Prove cancellation at admission, prefill, between decodes and during a failed write.
- [ ] 2.2a.5 Bound slow-reader buffers and prove no success after cancellation or disconnect.
- [ ] 2.2a.6 Prove cleanup and exact recovery after every terminal path.
- [ ] 2.2b.1 Consume the P3.2a admission/resource contract and define accept, queue and reject.
- [ ] 2.2b.2 Bound queue length, in-flight sessions, per-stream buffers and per-tier bytes.
- [ ] 2.2b.3 Define fairness order and the documented retryable overload class.
- [ ] 2.2b.4 Reject beyond-memory Flash-Next and DeepSeek packs before allocation.
- [ ] 2.2b.5 Add lifecycle counters and prove the next request succeeds after overload.
- [ ] 2.2c.1 Add an explicit exposure scope: loopback by default, `allowlist`, `lan`, `tailnet` or `any` only when named.
- [ ] 2.2c.2 Require a bearer credential for any exposed scope, from an env var or file path, never logged or committed.
- [ ] 2.2c.3 Add a declared `Host` allowlist checked before routing and refuse exposure without it or without a credential.
- [ ] 2.2c.4 Add the unauthorized and forbidden status classes to the limits manifest and reject before model work.
- [ ] 2.2c.5 Add a single-use guest host port forward for external client testing and prove it is torn down with the run.
- [ ] 2.2c.6 Resolve each scope to its addresses and admit only in-scope clients; refuse an unresolvable scope instead of widening.
- [ ] 2.2c.7 Prove per-scope admission and refusal with one allowed and one denied client per scope.


## P0 correction follow-up — product-loopback-09

- [ ] 2.3 Split product-loopback-08 by moving its scope list and refusal class into existing scenarios; preserve the original id, SHALL behavior, and owner.


## Requirement split follow-up — product-loopback-09

- [ ] 5.1 Split product-loopback-08 by moving scope and refusal detail into scenarios; preserve its existing owner, id and SHALL behavior.
