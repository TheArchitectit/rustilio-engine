## Decisions

- **Owned, complete assets gate release.** A candidate must have identity (device/inode/length/hash), header coverage and a declared role. Qwen4 35B-A3B is primary; Muse Glimmer 30B or Inkling-2-Mini is the second graph. Header facts never prove fit, completeness, pairing or usable context.
- **Release readiness is a conjunction.** Identity, P0-P4 measurements, measured P5 including the same-cell P5.2 primary qualification, quality/tool/error, sustained performance, packaging and controls must all pass. A missing cell is `NOT_RUN` with a blocker, owner and expiry, never a partial pass; `BLOCKED` is a workflow status that maps to `NOT_RUN`.
- **Expansion is a ledger, not a bundle.** Native, vision embedding parity, speculative verifier-only differential, product surfaces, multi-device and beyond-memory each carry their own gate, asset and evidence. One pass transfers nowhere.
- **Measurement precedes claims.** Baselines, methodology, cold/warm state and percentiles are declared before runs; decode uses actual predicted tokens, not the requested maximum. Resource budgets come from measured counters per tier and are checked before allocation.
- **P5 is required (D-LI-06 resolved for the GPU requirement).** Product inference is GPU-only on open GGUF, so every release claim includes the GPU envelope and P6.1 requires measured P5 including the same-cell P5.2 primary qualification. The CPU is a test-phase oracle only, with no CPU product backend, serving path or fallback; RAM/SSD staging is allowed. The alternate kernel driver H1 remains independent and blocked, and no driver is implemented or tested here; it is not a P6 deliverable, but any P5 evidence a P6 claim rests on must satisfy the P5 same-cell nvdriver requirement in addition to the stock controls (D-REV-4). P6.2a re-runs the second graph in its own release envelope on the GPU product path against the independent CPU oracle and consumes no P5.2 second-graph evidence (O-REV-1).

## Interfaces

- **Release manifest:** `{asset identity, header coverage, declared context, tensor types vs labels, sidecar coupling, P0-P5 evidence refs, open gaps}`. Hardlink aliases are one backing asset; each physical allocation or replica still consumes its own budget.
- **Gate result:** `{PASS | FAIL | NOT_RUN, cell, owner, command, evidence path, blocker, expiry}`. `BLOCKED` is workflow status only and maps to `NOT_RUN` with blocker, owner and expiry; no gate value is `BLOCKED`. Unknown is never `PASS`.
- **Operator surface:** model select, start/stop, status, fit/reject and logs; the engine serves its own runs. Cross-model routing, cascades and agent orchestration stay outside.
- **Qualification ledger:** `{track, asset, gate, evidence, owner, status}`, with a separate row for each expansion track and each beyond-memory candidate.

## Tradeoffs

- Depth before breadth: one daily model and one second graph are qualified before the wider backlog; schedule risk is accepted to avoid shallow claims.
- A single-file GGUF candidate simplifies identity and rollback; mixed-type shard sets (Flash-Next, DeepSeek) stay in admission tests rather than the first release.
- Native is not inferred from GGUF: Inkling's native pack is a separate qualification, which costs evidence but prevents a container conflation.
- Conservative `NOT_RUN` entries expose gaps instead of filling them with header or prototype evidence.
- No download and no unowned checkpoint: the absent Qwen3.6 35B pin stays historical, not a release path. This package selects no final quant, declares no measured result and signs off no release.
