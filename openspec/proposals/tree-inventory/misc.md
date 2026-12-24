# Remaining change packages — requirement inventory

**Queue item:** 3 (see `openspec/AUTOMATED-RUN-QUEUE.md`).

**Method:** read-only parse of `openspec/changes/*/specs/*/spec.md`; no spec text was edited. Proposed IDs are suggestions, not markers. Outside `alternate-driver-support`, the tree has no `<!-- id: -->` markers, so every row below is a proposal for an owner decision, not a binding.

The packages outside `inkling2-*`, `qwen36-*` and the active alternate-driver change.

## Summary

- Capabilities: **3**
- Requirements: **7**
- Scenarios: **13**
- Existing requirement IDs: **0**; proposed for review: **7**
- Proposed disposition for every unmarked requirement: `NOT_RUN`, owner `unassigned (D-1)`, reason `no source marker identified`. Do not add a marker or a `WIRED` row until the behavior is demonstrated.

## Packages

| Change | Capability | Requirement | Scen. | Current ID | Proposed ID | Proposed disposition | Evidence to inspect |
| --- | --- | --- | ---: | --- | --- | --- | --- |
| `session-resident-activations` | `resident-fp32-pipeline` | Validate the complete FP32 pipeline layout | 1 | — | `session-resident-activations-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `session-resident-activations` | `resident-fp32-pipeline` | Keep intermediate CUDA activations in the request workspace | 2 | — | `session-resident-activations-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `session-resident-activations` | `resident-fp32-pipeline` | Preserve fixture generation and separate hardware evidence | 2 | — | `session-resident-activations-03` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `smollm2-cpu` | `smollm2-cpu` | Verified CPU checkpoint | 2 | — | `smollm2-cpu-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `smollm2-cpu` | `smollm2-cpu` | Isolated decode in the shared runtime | 2 | — | `smollm2-cpu-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `strata-parity-baseline` | `parity-evidence` | Pinned product comparison | 2 | — | `strata-parity-baseline-01` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |
| `strata-parity-baseline` | `parity-evidence` | Proof before product parity | 2 | — | `strata-parity-baseline-02` | `NOT_RUN` (D-1) | proposal.md, design.md, tasks.md, traceability.md, sprints/ |

## What this is not

- Not a spec edit: no `<!-- id: -->` marker or `// spec:` binding was added.
- Not a disposition ledger: `.guardrails/spec-dispositions.json` is unchanged.
- Not evidence: a proposed ID names a requirement; it does not prove behavior.

