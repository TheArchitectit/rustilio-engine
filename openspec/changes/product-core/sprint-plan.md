# Sprint plan — product-core (P1)

**State:** proposed. No sprint is active, no implementation is authorized, and no model or hardware run is scheduled. This is P1 of the parent change `local-inference-2026`. **Queue:** [`tasks.md`](tasks.md) is the only completion truth. **Briefs:** [P1.1](sprints/01-artifact-lifecycle.md) and [P1.2](sprints/02-graph-state.md).

| Sub-sprint | Goal | Depends on | Owner role | Reviewer role | Effort | Exit gate |
| --- | --- | --- | --- | --- | --- | --- |
| P1.1a | Checked ingest, identity, shard join | P0 baseline | artifact engineer | independent spec auditor | M | alias and same-size-swap fixtures pass; partial sets labelled |
| P1.1b | Tensor truth, GGUF/native view, transactional load | P1.1a | artifact engineer | independent spec auditor | M–L | valid mixed types pass, misleading filenames are reported and contradictory tensor manifests reject; failure injection leaves nothing registered |
| P1.2a | Immutable model versus request state; operator matching | P1.1b + P3.2a resource contract; D-LI-02 | graph/runtime engineer | independent spec auditor | L | interleaved sessions independent; unsupported tensor refused; over-budget load rejected pre-allocation |
| P1.2b | Independent CPU oracle; Phase 1 graph, then cumulative model support | P1.2a; D-LI-02 | graph/runtime engineer | oracle reviewer, not the author | L | exact same-artifact token stream, stop and EOS parity on the Phase 1 graph; teacher-forced logits within a predeclared tolerance; no family branch in shared runtime |

Effort is relative sizing, not a schedule. Owner and reviewer are roles; a named person is recorded only in an authorized execution window, and the writer is never the reviewer.

## Order and parallelism
1. P0 completes first; P1.1a inherits its evidence ledger and gate integrity.
2. P1.1a is parallel-safe with P3.1 and P3.2; both inform it but do not block identity work.
3. P1.1b follows P1.1a; the adapter view depends on the identity and shard join contract.
4. P1.2a waits for P1.1b and the P3.2a resource contract; without it admission is a shape check, not a budget. P4.1 runs in parallel with P1.2 after the same P1.1 identity work and P3.2a contract, and additionally needs P3.1a.
5. P1.2b follows P1.2a; the oracle needs the immutable/request state split. Phase 1 qualifies the owned Qwen3.8 2B Q6_K graph. Later models reuse the same contracts only as support is added one model at a time.
6. P2 waits for P1.2 plus the admission contract; it inherits state isolation and bounds rather than re-deriving them.

P1.2 carried the parent decision D-LI-02. On 2026-12-28 the owner phased it (see [`../product-evidence/decisions.md`](../product-evidence/decisions.md) section 9): Phase 1 builds the runtime around the owned Qwen3.8 2B Q6_K graph; the Qwen4 daily primary and the Muse or Inkling second graph are later phases, not selected now. The D-LI-02 blocker is retired by that record; P1.2a and P1.2b still require the exact artifact identity and their normal entry dependencies.

## Stops and rollback
- Stop at any unapproved model read, full-file acquisition, device action or live run; record `NOT_RUN` with the blocker and never substitute a header for a measurement.
- Stop a sub-sprint on silent fallback, retry into green, tolerance widening or a relabelled partial artifact; those are failed gates.
- Rollback is package-local: revert the sub-sprint's code and tests together. A rejected load leaves no registered model or staged buffers, and no owned-store data is deleted.
- Each exit gate records artifact identity, inputs, commands, tolerance where used and evidence label. A green fixture is not a model capability.

## Definition of done
P1 is done when every task has evidence at the handed-off head, all requirements in [artifact-lifecycle](specs/artifact-lifecycle/spec.md) and [graph-state](specs/graph-state/spec.md) are covered or `NOT_RUN` with owner and blocker, and the independent reviewer returns `PASS`. It makes no support claim for any family.
