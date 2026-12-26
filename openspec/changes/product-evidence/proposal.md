# Proposal — product evidence (P0)

## Why

RUSTILIO is a pre-alpha Rust inference engine. Evidence is fragmented: bounded prototype slices, header-covered model assets, historical snapshots and upstream release claims sit beside a moving working tree. Without one evidence baseline, downstream work can pin a different tree, treat a header-only asset as complete, or choose a performance threshold after seeing results. The goal remains local inference on constrained consumer hardware with GPU/RAM/SSD tiering, read-ahead and interchangeable Rust operators. Local serving is in scope; cross-model routing, cascades and agent orchestration are not. The owned models drive design decisions; loader support is not a selection criterion.

## What Changes

- Add proposed P0 child `product-evidence` under `local-inference-2026`, with two capabilities:
  - `baseline-ledger` pins `188dfde` as the immutable evidence tree, treats `582794f` and historical snapshots as labelled evidence only, records reference provenance with one evidence class per row (measured, inspected, inferred or unverified; `NOT_RUN` is a gate disposition, not an evidence class), keeps sensitive operational detail in infra-info, and seeds the portfolio manifest and workload contracts. Each contract declares quality and performance targets, and the minimum sample count, before any result.
  - `gate-integrity` defines tri-state gate records (`PASS`, `FAIL`, `NOT_RUN`), requires a named blocker, owner role and expiry on `NOT_RUN` rows only, binds results to head and environment with the command or check, records the evidence its gate type produces — captured command output for a runtime gate, inspected evidence (a reviewer attestation) for a documentation-review gate — forbids weakening or retry-to-green, and records safety and support-claim bounds.
- The package defines documentation contracts only. No engine behavior, CI, services, driver or device action, model read, model run or download is part of it. The 2026-12-26 lifecycle addendum narrowly repairs the existing offline product-plan structural validator and its stdlib tests so independent sub-sprint acceptance is not impossible; it adds no model/runtime test or support claim.

## Impact

- Planning-only artifacts; no runtime behavior or support claim changes.
- A stale branch tip, docs-only successor, uncommitted tree or review snapshot cannot silently become baseline; a header-only, partial, aliased or absent asset cannot enter a workload contract as complete, fit, paired or usable.
- Numeric targets remain open until declared before P3 measurements; until then dependent gates are `NOT_RUN`, not green. Downstream P1.1, P3.2 and P3.1 may start only after the P0 ledger and workload contracts exist.

Links: [design](design.md), [tasks](tasks.md), [traceability](traceability.md), [sprint plan](sprint-plan.md), [baseline-ledger spec](specs/baseline-ledger/spec.md), [gate-integrity spec](specs/gate-integrity/spec.md). Baseline documents, pinned at the immutable baseline commit `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (`188dfde`) and read at that exact commit, never at a moving relative link: [README](https://github.com/TheArchitectit/rustilio-engine/blob/188dfdea0f5a984d3d601fccac968eb017c4ef3e/README.md), [architecture](https://github.com/TheArchitectit/rustilio-engine/blob/188dfdea0f5a984d3d601fccac968eb017c4ef3e/docs/architecture.md), [parity inventory](https://github.com/TheArchitectit/rustilio-engine/blob/188dfdea0f5a984d3d601fccac968eb017c4ef3e/docs/parity/strata-v0.2.38.md), [dispatch guide](https://github.com/TheArchitectit/rustilio-engine/blob/188dfdea0f5a984d3d601fccac968eb017c4ef3e/openspec/SPRINTS.md).
