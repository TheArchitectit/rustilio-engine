# Sprint 02 — graph state (P1.2)

**Goal:** separate immutable prepared weights from request-owned state, match every tensor to a declared operator before execution, and qualify the Phase 1 owned graph against an independent, same-artifact CPU oracle. Later models reuse the same contracts as support is added one graph at a time.
**Entry:** P1.1b accepted and the P3.2a resource contract recorded. Phase 1 is the exact owned Qwen3.8 2B Q6_K artifact named by the 2026-12-28 D-LI-02 record, not a generic small Qwen3 and not a new model. Qwen4-35B-A3B and the Muse or Inkling second graph are deferred phases. Header evidence only; no run until a separate authorization.
**Owner role:** graph/runtime engineer. **Reviewer role:** independent spec auditor, plus an oracle reviewer who did not write the oracle. **Effort:** L each.

## P1.2a — immutable model state and operator matching
**Deliverables:** ownership boundary for weights, tables and constants; request-owned KV, recurrent/repeat, scratch and sampler state; operator capability declarations; a matcher that refuses before execution; admission using the P3.2 budget.
**Tests:** two interleaved sessions with different prompts produce their solo outputs; an errored session drops state and perturbs nothing; an unsupported dtype/layout returns a typed error naming tensor and operator; an over-budget load is rejected before allocation.
**Pass / stop:** all four classes green, state map written, reviewer confirms no mutable prepared field and no silent precision/device substitution. Fail on shared buffers, retry at another precision, or allocation before admission; if the resource contract is absent or contradicted, stop rather than invent a budget.
**Rollback / evidence:** revert runtime and state code together, drop sessions, persist no registration; QA note carries state map, tests, refusal output, admission numbers and verdict.

## P1.2b — independent oracle, then cumulative model support
**Entry:** P1.2a accepted; oracle author is independent of the operator author.
**Deliverables:** CPU oracle on a separate path run on the same artifact with pinned inputs, exact expected token streams, stops and EOS, and teacher-forced logits with a predeclared tolerance; Phase 1 qualification of the owned Qwen3.8 2B Q6_K graph, including its supported state and operator set. Later models add their own graph through the same artifact view, session contract and operator match, with their own evidence and no family branch.
**Tests:** exact same-artifact token stream, stop and EOS parity on the Phase 1 graph and logits within tolerance; post-prefill state matches the oracle's incremental step; adding or removing a sidecar does not change target tokens; a logit-tolerance change or family branch fails review. Later-model tests are NOT_RUN until their own phase starts.
**Pass / stop:** the Phase 1 graph agrees exactly on tokens, stops and EOS, the logit tolerance was recorded before results, and family/container specifics stay in adapters. Any mismatch is a failed qualification, never patched; a needed family branch stops the sprint and returns to design; never select a model by loader convenience.
**Rollback / evidence:** oracle and graph code revert together; no logit tolerance or fixture weakened and no artifact published as qualified. QA note carries oracle hash, inputs, tolerance, the Phase 1 comparison, reuse checklist and verdict; later-model comparisons stay NOT_RUN.

## Handoff
P1 completes only when both capability specs are covered or explicitly `NOT_RUN`. P2 may then start on the admission contract; P4.1 runs in parallel with P1.2 and shares P1.1 and the P3.2a contract, plus P3.1a. No performance, device, tiering or support claim is earned here.
