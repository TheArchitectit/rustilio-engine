# P2.2 — request lifecycle

Entry and dependencies: P1.2, P2.1b and, for P2.2b, the P3.2a admission/resource contract are recorded. Owner role: runtime lifecycle writer. Reviewer role: independent concurrency and resource auditor in a separate session. Effort: 4 writer-days. Rollback: keep the verified serial handler as default; disable the scheduler switch and revert this sub-sprint only.

Observable pass: two overlapping sessions on the primary graph, and the same pattern on the second graph, return exact independent outputs; cancellation at every boundary yields no success and no further decode; a full queue or over-budget request is rejected before allocation; state and memory return to the pre-test baseline; the next request succeeds.

Stop: cross-session state, a success after cancellation or disconnect, an unbounded queue or buffer, allocation before rejection, a preempted CPU decode claimed without evidence, or any throughput or production-readiness claim. Record and stop.

## P2.2a — session isolation and observed cancellation

Deliverables: the request state machine and single terminal outcome; explicit session ownership of KV/SSM/activation state; cooperative cancellation at decode boundaries and observed writes; bounded per-stream buffers; cleanup on every terminal path.

Tests: interleaved A/B/A on the primary graph; the same pattern on the second graph under its own declared tier budget; cancel at admission, during prefill, between decodes and during a failed write; slow-reader backpressure; repeated cancel/requeue cycles; no residual state or retained session after any terminal path.

## P2.2b — bounded admission and backpressure

Deliverables: admission that consumes the resource contract and returns accept, queue or reject; bounds for queue length, in-flight sessions, per-stream buffers and per-tier bytes; a stated fairness order; documented status classes (400 malformed/unsupported, 404 model, 413 body, 429 queue or budget, 503 inference failure); beyond-memory policy.

Tests: queue-full rejection; declared-budget rejection before allocation; Flash-Next and DeepSeek packs rejected as beyond-memory rather than attempted; mixed primary and second-graph requests under one bound; slow reader; recovery and counter accuracy after overload, failure and cancellation.

Evidence: a QA note with the state trace, session identities, cancellation boundaries, queue and memory counters, raw logs, oracle hashes and the reviewed head. No model or credential bytes are stored.
