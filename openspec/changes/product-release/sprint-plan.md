# Sprint plan — product release

**Parent:** proposed P6 child of `local-inference-2026`. **Work queue:** [tasks.md](tasks.md); a checked box there is the only completion truth. **Capability specs:** [release-readiness](specs/release-readiness/spec.md), [expansion-qualification](specs/expansion-qualification/spec.md). **Briefs:** [P6.1](sprints/01-release-readiness.md), [P6.2](sprints/02-expansion-qualification.md).

## Route

Order: P6.1a → P6.1b → P6.2a → P6.2b. P6.1 and P6.2 are separately gated; P6.2 does not block P6.1. P6.1 requires P0-P4 results including actual measurements, and P5 only when a GPU envelope or claim needs it. P6.2a is the release-envelope second-graph qualification (CPU/runtime contract and resource evidence); it consumes nothing from the P5.2 device-path second-graph qualification as credit and re-runs what its own gate names. P6.2a also requires P1.2, P4.1 and the P3.2a resource contract; P6.2b additionally requires the P5 rows when a device claim is made (O-REV-1). P6.1 precedes P6.2 because a second graph is only meaningful after the shared runtime serves one daily workload; within each file, assembly precedes acceptance. No pass is cross-credited, P5 is conditional, and H1 is independent and blocked.

| Sub-sprint | Depends on | Owner / separate reviewer | Effort | Observable pass / stop | Rollback / evidence |
| --- | --- | --- | --- | --- | --- |
| P6.1a Release candidate assembly | P0-P4 closed with measurements; P5 if GPU envelope claimed | Release engineer / independent QA auditor | M, 3-5 sessions | Pass: identity, manifest, package and controls evidenced. Stop: missing measurement or header-only fit/context claim. | Keep prior package and ledger; release evidence note |
| P6.1b Daily-use acceptance | P6.1a | QA engineer / independent release auditor | M-L, 5-8 sessions | Pass: every quality, tool, error, sustained and envelope gate on the exact cell. Stop: any failed or unobserved gate. | Prior package remains; acceptance evidence note |
| P6.2a Release-envelope second-graph qualification | P6.1b, P1.2, P4.1 and the P3.2a resource contract | Model adapter engineer / independent QA auditor | M-L, 5-8 sessions | Pass: one distinct graph through the same release-envelope contract with oracle and resource evidence; no P5.2 credit. Stop: runtime fork, header-only pairing or partial asset. | Prior candidate remains; graph evidence note |
| P6.2b Expansion qualification registry | P6.2a; P5 for device claims | Qualification lead / independent auditor | M, 3-5 sessions | Pass: every track has its own gate, owner and status. Stop: bundled or inherited claim. | Documentation-only; qualification ledger |

## Rules

- Owner and reviewer roles are roles, not assignments. The reviewer is a different session and never the writer.
- A gate runs on the exact candidate, configuration and environment it reports. A result from another cell is non-comparative.
- `NOT_RUN` is not green. Missing evidence stops the track with the cell, blocker, owner and expiry named; `BLOCKED` is only the matching workflow status, never a gate value.
- No model download, live model run, hardware action, driver action, negative device test, service restart or external access is part of authoring or review of this documentation package, and LLMs remain off here. Sprint execution is a different, separately authorized activity: the sustained runs that P6.1b and P6.2a require are in scope and run only in an authorized window under the safety envelope that applies to the cell, following the [P6.1](sprints/01-release-readiness.md) and [P6.2](sprints/02-expansion-qualification.md) briefs; no window is authorized now.
- One evidence note per sub-sprint, updated in the same change that records its verdict.

## Definition of done for P6

P6.1 is done when one complete owned daily model passes identity, quality, tool, error, sustained performance, packaging and operator-control gates on the declared cell. P6.2 is done when one distinct second graph passes the same runtime contract and every expansion track has an independent status. Neither done state implies the other, and neither is a portfolio-wide support claim.
