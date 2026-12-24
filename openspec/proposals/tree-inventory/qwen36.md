# Qwen3.6 change packages — requirement inventory

**Queue item:** 2 (see `openspec/AUTOMATED-RUN-QUEUE.md`).

**Method:** read-only parse of `openspec/changes/*/specs/*/spec.md`; no spec text was edited. Proposed IDs are suggestions, not markers. Outside `alternate-driver-support`, the tree has no `<!-- id: -->` markers, so every row below is a proposal for an owner decision, not a binding.

The `qwen36-*` packages: GGUF, operators, blocks, generation, chat and SDK interop.

## Summary

- Capabilities: **14**
- Requirements: **17**
- Scenarios: **36**
- Existing requirement IDs: **0**; proposed for review: **17**
- Proposed disposition for every unmarked requirement: `NOT_RUN`, owner `unassigned (D-1)`, reason `no source marker identified`. Do not add a marker or a `WIRED` row until the behavior is demonstrated.

## Packages

| Change | Capability | Requirement | Scen. | Current ID | Proposed ID | Proposed disposition | Evidence to inspect |
| --- | --- | --- | ---: | --- | --- | --- | --- |
| `qwen36-anthropic-local-messages` | `anthropic-local-messages` | Local plain-text Anthropic Messages | 2 | — | `qwen36-anthropic-local-messages-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-attention-recurrence` | `qwen36-operators` | Stateful Qwen3.6 CPU components | 3 | — | `qwen36-attention-recurrence-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md |
| `qwen36-chat-continuation` | `qwen36-chat-generation` | Independently verified packed Qwen3.6 chat feedback | 2 | — | `qwen36-chat-continuation-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-decoder-block` | `qwen36-block` | Complete recurrent decoder-block behavior | 2 | — | `qwen36-decoder-block-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-file-backed` | `qwen36-memory` | Exact indexed memory categories and bounded file-backed execution | 2 | — | `qwen36-file-backed-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-four-block-stack` | `qwen36-prefix` | Exact first four Qwen3.6 text decoder blocks | 2 | — | `qwen36-four-block-stack-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-gguf-foundation` | `qwen36-gguf-probe` | Bounded GGUF index inspection | 2 | — | `qwen36-gguf-foundation-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-gguf-foundation` | `qwen36-gguf-probe` | Checked common-backend projection | 2 | — | `qwen36-gguf-foundation-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-gguf-foundation` | `qwen36-gguf-probe` | Exact routed and shared FFN behavior | 2 | — | `qwen36-gguf-foundation-03` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-greedy-generation` | `qwen36-generation` | Real raw-text Qwen3.6 shared generation | 2 | — | `qwen36-greedy-generation-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-local-chat-api` | `local-chat-api` | Verified local non-streaming chat | 3 | — | `qwen36-local-chat-api-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-local-chat-stream` | `local-chat-stream` | Live local SSE text | 3 | — | `qwen36-local-chat-stream-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-packed-text-chat` | `qwen36-chat` | Pinned Qwen3.6 plain-text chat requests | 2 | — | `qwen36-packed-text-chat-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-packed-text-chat` | `qwen36-chat` | Shared chat termination | 1 | — | `qwen36-packed-text-chat-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-standard-sdk-interop` | `standard-sdk-interop` | Official SDK interoperability on loopback | 2 | — | `qwen36-standard-sdk-interop-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, sprints/ |
| `qwen36-streamed-base` | `qwen36-streamed-base` | Verified file-backed CPU base decoder state evolution | 2 | — | `qwen36-streamed-base-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `qwen36-vocabulary-head` | `qwen36-vocab` | Verified real packed head on a raw Qwen3.6 prefix | 2 | — | `qwen36-vocabulary-head-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |

## What this is not

- Not a spec edit: no `<!-- id: -->` marker or `// spec:` binding was added.
- Not a disposition ledger: `.guardrails/spec-dispositions.json` is unchanged.
- Not evidence: a proposed ID names a requirement; it does not prove behavior.

