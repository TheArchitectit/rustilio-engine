# Work sets — local inference 2026

Frozen. Live state is on the slice-ledger branch.

This is the claim index for the route table in
[`sprint-plan.md`](sprint-plan.md) and the traceability map in
[`traceability.md`](traceability.md). The plan file is the route; this file is
the live state. See the repo-wide [collaboration guide](../../COLLABORATION.md)
for the working agreement and [`claims/`](../../claims/README.md) for the
per-claim records that track several agents at once.

A row is a claimable set. To claim one, fill `Claim` and change `State` to
`claimed` in the same change as the work branch. A set is complete only when its
task boxes carry evidence, its reviewer note is recorded, and the route and
traceability maps are updated in the same diff.

| Set | Phase | Capability | Child change | Brief | Depends on | Exit gate | State | Claim |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| P0.1a | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md) | [01 baseline ledger](../product-evidence/sprints/01-baseline-ledger.md) | — | Pin, drift, reference provenance and snapshot index reviewed | complete, audited PASS | PR #5 |
| P0.1b | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md) | [01 baseline ledger](../product-evidence/sprints/01-baseline-ledger.md) | P0.1a | Manifest rows and pre-declared workload contracts reviewed | proposed, not started | |
| P0.2a | P0.2 | `gate-integrity` | [`product-evidence`](../product-evidence/sprint-plan.md) | [02 gate integrity](../product-evidence/sprints/02-gate-integrity.md) | P0.1a | Tri-state schema rejects blank, skip, stale and retry cases | complete, audited PASS | work/p02a-gate-schema |
| P0.2b | P0.2 | `gate-integrity` | [`product-evidence`](../product-evidence/sprint-plan.md) | [02 gate integrity](../product-evidence/sprints/02-gate-integrity.md) | P0.1b, P0.2a | Gate inventory and safety matrix reviewed | proposed, not started | |
| P1.1 | P1 | `artifact-lifecycle` | [`product-core`](../product-core/sprint-plan.md) | [01 artifact lifecycle](../product-core/sprints/01-artifact-lifecycle.md) | all P0, D-LI-03 | Whole-file identity and adapter contract | proposed, not started | |
| P1.2 | P1 | `graph-state` | [`product-core`](../product-core/sprint-plan.md) | [02 graph state](../product-core/sprints/02-graph-state.md) | P1.1, P3.2a contract, D-LI-02 | Two graph contracts on one runtime | proposed, not started | |
| P2.1 | P2 | `text-contract` | [`product-loopback`](../product-loopback/sprint-plan.md) | [01 text contract](../product-loopback/sprints/01-text-contract.md) | P1.2, P3.2a admission | Golden text, reasoning and tool traces | proposed, not started | |
| P2.2 | P2 | `request-lifecycle` | [`product-loopback`](../product-loopback/sprint-plan.md) | [02 request lifecycle](../product-loopback/sprints/02-request-lifecycle.md) | P1.2, P3.2a, P2.1 | Overlap, cancel, isolation and bounds | proposed, not started | |
| P3.1a | P3.1 | `matched-benchmark` | [`product-measurement`](../product-measurement/sprint-plan.md) | [01 matched benchmark](../product-measurement/sprints/01-matched-benchmark.md) | all P0 | Methodology fixed before results | proposed, not started | |
| P3.1b | P3.1 | `matched-benchmark` | [`product-measurement`](../product-measurement/sprint-plan.md) | [01 matched benchmark](../product-measurement/sprints/01-matched-benchmark.md) | P1.2, P3.1a | Raw paired samples per path | proposed, not started | |
| P3.2a | P3.2 | `resource-accounting` | [`product-measurement`](../product-measurement/sprint-plan.md) | [02 resource accounting](../product-measurement/sprints/02-resource-accounting.md) | all P0 | Written algebra, admission contract, fail-before-allocation | proposed, not started | |
| P3.2b | P3.2 | `resource-accounting` | [`product-measurement`](../product-measurement/sprint-plan.md) | [02 resource accounting](../product-measurement/sprints/02-resource-accounting.md) | P1.2, P3.2a, P4.1 | Measured counters and step function | proposed, not started | |
| P4.1 | P4 | `packed-operators` | [`product-efficiency`](../product-efficiency/sprint-plan.md) | [01 packed operators](../product-efficiency/sprints/01-packed-operators.md) | P1.1, P3.1a, P3.2a | Packed parity; bounded scratch | proposed, not started | |
| P4.2 | P4 | `residency-policy` | [`product-efficiency`](../product-efficiency/sprint-plan.md) | [02 residency policy](../product-efficiency/sprints/02-residency-policy.md) | P1.2, P4.1, P3.2a | Exercised tier plan and read-ahead | proposed, not started | |
| P5.1a | P5.1 | `device-qualification` | [`product-accelerator`](../product-accelerator/sprint-plan.md) | [01 device qualification](../product-accelerator/sprints/01-device-qualification.md) | all P0, D-LI-05 | Stock fixture matches CPU on a qualified device | proposed, not started | |
| P5.1b | P5.1 | `device-qualification` | [`product-accelerator`](../product-accelerator/sprint-plan.md) | [01 device qualification](../product-accelerator/sprints/01-device-qualification.md) | P5.1a PASS, P1.1, P1.2 CPU reference, P3.2a, P4.1 plus calibration backend | Real calibration path matches its CPU reference | proposed, not started | |
| P5.2 | P5 | `accelerated-inference` | [`product-accelerator`](../product-accelerator/sprint-plan.md) | [02 accelerated inference](../product-accelerator/sprints/02-accelerated-inference.md) | P5.1b PASS, P4, P1.2 | Interchangeable backend; rollback, transfer, split plan and primary | proposed, not started | |
| P6.1 | P6 | `release-readiness` | [`product-release`](../product-release/sprint-plan.md) | [01 release readiness](../product-release/sprints/01-release-readiness.md) | P0–P4 measurements, P5 if claimed | PASS on every ratified threshold, otherwise FAIL/NOT_RUN | proposed, not started | |
| P6.2a | P6.2 | `expansion-qualification` | [`product-release`](../product-release/sprint-plan.md) | [02 expansion qualification](../product-release/sprints/02-expansion-qualification.md) | P6.1 PASS | Second graph qualified for a platform claim | proposed, not started | |
| P6.2b | P6.2 | `expansion-qualification` | [`product-release`](../product-release/sprint-plan.md) | [02 expansion qualification](../product-release/sprints/02-expansion-qualification.md) | P6.2a PASS | Each expansion separately gated | proposed, not started | |

## Notes

- P0.1a is complete: see [`../product-evidence/ledger.md`](../product-evidence/ledger.md)
  and its reviewer note. The pin is public history; the pre-scrub labels are
  historical only.
- `P6.2` is one route-table row but two claimable sets: the second graph is
  mandatory for a platform claim, and each expansion is a separate gate.
- A CPU result does not satisfy a packed, tiered or device cell. P3
  measurements repeat for each path when it becomes available.
- The alternate driver stays an independent HOLD; no set here requires it.
