# Traceability

Requirement names below are the exact headings in the two capability specs. Task IDs refer to [tasks.md](tasks.md); sprint routes are in [sprint-plan.md](sprint-plan.md). No requirement is implemented by this package.

| Requirement | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Daily-use release requires a complete owned model and measured envelope | P6.1a, P6.1b | 1.1, 1.2, 2.4 | Release manifest and ledger; measured per-tier envelope; release evidence note | Candidate identity/hash, completeness and P0-P4 measurements are not yet recorded |
| Quality, tool and error gates are observed, not inferred | P6.1b | 2.1, 2.2 | Quality oracle comparison; tool-call and malformed-input cases; acceptance note | No owned-model quality, tool or error run exists |
| Sustained performance is measured against declared baselines | P6.1b | 2.3 | Declared method plus sustained prefill/TTFT/decode percentiles | No daily-model sustained measurement exists; P5 not run |
| Packaging and operator controls are tested as shipped | P6.1a | 1.3 | Package/control/restart/rollback test record | No packaged release or operator surface exists |
| Second graph qualifies through the same runtime | P6.2a | 3.1-3.4 | Graph identity, oracle tokens, quality/tool/error and resource record | Muse and Inkling are both unqualified candidates; no graph run exists |
| Expansion tracks are gated independently | P6.2b | 4.1-4.5 | Qualification ledger with one row per track | Native, vision, speculative differential, product surfaces, multi-device and beyond-memory are all `NOT_RUN` |
| Sidecars and partial assets fail closed | P6.2a, P6.2b | 3.1, 3.3; 4.1-4.3 | Sidecar-coupling checks; partial-set rejection; verifier-only differential | No coupled sidecar or partial-set test exists; the 2/5 DeepSeek set is rejected, not runnable |

Every status above is a plan state. The candidate's declared context remains a header fact, not usable context; Qwen4 35B-A3B is a proposed primary candidate, not a support claim; the second-graph candidate is unselected; Flash-Next and DeepSeek are admission tests, not release targets; and H1 is independent and blocked and not a P6 deliverable, though any P6 claim resting on P5 evidence must meet the P5 same-cell nvdriver requirement in addition to the stock controls (D-REV-4).
