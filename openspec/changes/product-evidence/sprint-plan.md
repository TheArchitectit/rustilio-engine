# Sprint plan — product evidence (P0)

**State:** P0.1a and P0.2a historically accepted; P0.1b and P0.2b open. Task 2.5 must verify subsequent requirements before P0 exits. The work queue is [tasks.md](tasks.md); the route and handoff map is this file. Briefs: [01 baseline ledger](sprints/01-baseline-ledger.md), [02 gate integrity](sprints/02-gate-integrity.md). Specs: [baseline-ledger](specs/baseline-ledger/spec.md), [gate-integrity](specs/gate-integrity/spec.md).

## Route

| Sub-sprint | Goal | Depends on | Owner role | Reviewer role | Effort | Exit and stop | Artifact |
| --- | --- | --- | --- | --- | --- | --- | --- |
| P0.1a | Pin baseline and provenance | none | evidence writer | independent auditor | 0.5 day | Ledger complete; stop on an unlabelled fact or a snapshot used as baseline | ledger record |
| P0.1b | Portfolio manifest and workload contracts | P0.1a | evidence writer | independent auditor | 1 day | Identity and pre-declared targets; stop on a header-only claim or invented identity | manifest and contracts |
| P0.2a | Tri-state gate schema | P0.1a | gate writer | independent auditor | 0.5 day | Schema rejects blank, skip, stale and retry cases; stop on any implied pass | gate contract |
| P0.2b | Gate inventory, safety and claim matrix | P0.1b and P0.2a | gate writer | independent auditor | 1 day | Every gate tri-state; `NOT_RUN` rows name blocker, owner role and expiry (or the `BLOCKED: architect input (see evidence-governance-addenda)` placeholder when one is not supplied); stop on a `NOT_RUN` without a named blocker, an invented owner or expiry, or an unsupported claim | inventory and safety record |

## Order

- P0.1a first. P0.1b and P0.2a can run in parallel after P0.1a. P0.2b follows P0.1b and P0.2a.
- P0 exits only when both specs' scenarios are reviewed, every task is checked with evidence or left open with a named blocker, and no support claim exceeds a measured cell.
- For scheduling, use the [current slice dependencies](../../slices/registry.jsonl), not a stage-wide barrier. The original phase plan follows. P1.2 and P4.1 run in parallel after P1.1 and the P3.2a resource contract; P4.1 also needs P3.1a. P4.2 follows P1.2, P4.1 and the P3.2a contract. P2 follows P1.2 and the admission contract. Only the P5.1a stock fixture is independent after P0 and D-LI-05 on a named GPU host, and a missing or nonpassing fixture always stops. P5.1b (real Qwen3.8 2B Q6_K calibration) requires P5.1a PASS, P1.1 verified identity, a P1.2 CPU reference for that calibration graph, P3.2a admission and a minimal packed device operator path (P4.1 plus the calibration backend brought up in P5.1b, not depending on P5.2). P5.2 adds general backend coverage, transfer, split plan and primary. Every P5 qualification also requires a same-cell nvdriver PASS beside the stock P5.1a/b controls (D-REV-4); Execution proceeds as self-authorized work: the AI sets up its own safeguards and executes on the named cell, and H1 is a separate self-authorized track. P6.1 follows P0 through P4 results including measurements and the measured P5 result including the same-cell P5.2 primary qualification (D-LI-06 resolved for the GPU requirement: product inference is GPU-only on open GGUF; the CPU is a test-phase oracle only, with no CPU product backend, serving or fallback; RAM/SSD staging is allowed); P6.2 is separately gated, with the P5.2 device-path second graph and the P6.2a release-envelope rerun on the GPU product path against the independent CPU oracle keeping separate evidence that is never cross-credited (O-REV-1). P3 measurements repeat for each path when available.

## Review and rollback

- The writer and reviewer are different sessions; no named assignees. The reviewer reads artifacts and re-checks evidence, then returns PASS, PASS WITH FINDINGS or FAIL.
- A P0 result is documentation only; rollback supersedes a ledger or gate record with a new dated entry or reverts package files, never rewriting history, deleting a failing record or changing the pin. Evidence stays with the artifact it supports, and a plan document is not a completion claim.
