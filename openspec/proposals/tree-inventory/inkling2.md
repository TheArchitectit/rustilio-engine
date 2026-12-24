# Inkling2 change packages — requirement inventory

**Queue item:** 1 (see `openspec/AUTOMATED-RUN-QUEUE.md`).

**Method:** read-only parse of `openspec/changes/*/specs/*/spec.md`; no spec text was edited. Proposed IDs are suggestions, not markers. Outside `alternate-driver-support`, the tree has no `<!-- id: -->` markers, so every row below is a proposal for an owner decision, not a binding.

The `inkling2-*` packages: coda, prelude, core, SWA, MoE and text surfaces.

## Summary

- Capabilities: **22**
- Requirements: **31**
- Scenarios: **56**
- Existing requirement IDs: **0**; proposed for review: **31**
- Proposed disposition for every unmarked requirement: `NOT_RUN`, owner `unassigned (D-1)`, reason `no source marker identified`. Do not add a marker or a `WIRED` row until the behavior is demonstrated.

## Packages

| Change | Capability | Requirement | Scen. | Current ID | Proposed ID | Proposed disposition | Evidence to inspect |
| --- | --- | --- | ---: | --- | --- | --- | --- |
| `inkling2-coda-continuation` | `inkling2-coda-continuation` | Interior layer-19 coda residual | 2 | — | `inkling2-coda-continuation-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-coda-entry` | `inkling2-coda-entry` | Controlled Inkling first coda visit | 3 | — | `inkling2-coda-entry-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-coda-exit` | `inkling2-coda-exit` | Final global coda visit | 2 | — | `inkling2-coda-exit-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-coda-head-link` | `inkling2-coda-head-link` | Atomic controlled coda and head | 3 | — | `inkling2-coda-head-link-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-coda-q8` | `inkling2-coda-q8` | Checked Q8_0 coda visit | 2 | — | `inkling2-coda-q8-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-coda-tail-static` | `inkling2-coda-tail-static` | Atomic last two sliding coda visits | 2 | — | `inkling2-coda-tail-static-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-first-core-global` | `inkling2-first-core-global` | First-pass global core visit with three depth entries | 2 | — | `inkling2-first-core-global-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-first-core-static` | `inkling2-first-core-static` | Bounded first-pass physical static core segment | 2 | — | `inkling2-first-core-static-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-first-core-visit` | `inkling2-first-core-visit` | First packed loop visit extends the prelude | 2 | — | `inkling2-first-core-visit-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-first-pass-completion` | `inkling2-first-pass-completion` | Final global visit of first core pass | 2 | — | `inkling2-first-pass-completion-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-first-swa` | `inkling2-first-swa` | Real layer-zero static sliding attention | 1 | — | `inkling2-first-swa-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-first-swa` | `inkling2-first-swa` | Failure atomicity | 1 | — | `inkling2-first-swa-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-full-output-head` | `inkling2-full-output-head` | All unpadded Inkling output scores | 2 | — | `inkling2-full-output-head-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-global-prelude` | `inkling2-global-prelude` | Exact packed global attention boundary | 2 | — | `inkling2-global-prelude-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-layer-zero` | `inkling2-layer-zero` | Complete first physical Inkling layer | 1 | — | `inkling2-layer-zero-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-layer-zero` | `inkling2-layer-zero` | Layer state transaction | 1 | — | `inkling2-layer-zero-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-packed-moe` | `inkling2-packed-moe` | Bounded Inkling GGUF indexing | 2 | — | `inkling2-packed-moe-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-packed-moe` | `inkling2-packed-moe` | Checked Inkling routed expert transform | 2 | — | `inkling2-packed-moe-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-raw-tokenizer` | `inkling2-raw-tokenizer` | Exact supported Inkling tokenizer artifact | 1 | — | `inkling2-raw-tokenizer-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-raw-tokenizer` | `inkling2-raw-tokenizer` | Explicit raw control parsing | 1 | — | `inkling2-raw-tokenizer-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-raw-tokenizer` | `inkling2-raw-tokenizer` | Lossless valid token bytes and checked text decode | 1 | — | `inkling2-raw-tokenizer-03` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-repeat-entry-controller` | `inkling2-repeat-entry-controller` | First repeated-layer cross-pass controller operators | 1 | — | `inkling2-repeat-entry-controller-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-sampled-output-head` | `inkling2-sampled-output-head` | Isolated Inkling output depth and sampled logits | 2 | — | `inkling2-sampled-output-head-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-second-core-block-boundary` | `inkling2-second-core-block-boundary` | First core pass second block boundary | 3 | — | `inkling2-second-core-block-boundary-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-static-prelude` | `inkling2-static-prelude` | Depth mixing across packed static layers | 1 | — | `inkling2-static-prelude-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-static-prelude` | `inkling2-static-prelude` | Atomic static prelude step | 1 | — | `inkling2-static-prelude-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `inkling2-text-chat-prompt` | `inkling2-text-chat-prompt` | Named effort and text-history framing | 1 | — | `inkling2-text-chat-prompt-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-text-chat-prompt` | `inkling2-text-chat-prompt` | Named effort and generation boundary | 2 | — | `inkling2-text-chat-prompt-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-text-chat-prompt` | `inkling2-text-chat-prompt` | Structural controls stay separate from literal content | 2 | — | `inkling2-text-chat-prompt-03` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-text-output-dialect` | `inkling2-text-output-dialect` | Token-aware text and reasoning | 3 | — | `inkling2-text-output-dialect-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `inkling2-text-output-dialect` | `inkling2-text-output-dialect` | Stop and failure boundaries | 3 | — | `inkling2-text-output-dialect-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |

## What this is not

- Not a spec edit: no `<!-- id: -->` marker or `// spec:` binding was added.
- Not a disposition ledger: `.guardrails/spec-dispositions.json` is unchanged.
- Not evidence: a proposed ID names a requirement; it does not prove behavior.

