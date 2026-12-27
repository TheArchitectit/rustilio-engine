# Sprint plan — product efficiency (P4)

**State:** proposed. No sprint is started, authorized or scheduled; LLMs OFF. The work queue is [tasks.md](tasks.md); the briefs are [P4.1](sprints/01-packed-operators.md) and [P4.2](sprints/02-residency-policy.md).

## Order and dependencies

P0 precedes everything. Then P1.1, P3.2a (resource contract) and P3.1a (benchmark design) proceed in parallel. P4.1a/P4.1b run in parallel with P1.2; both need P0, P1.1 and the P3.2a contract, and P4.1 also needs the P3.1a cell definitions. P4.2a requires P1.2, the P3.2a contract, an audited P4.1 and the parent decision D-LI-02; P4.2b follows P4.2a and stays blocked on D-LI-02 as well. P3 measurements repeat for each path once it exists. Only the P5.1a stock fixture is independent after P0 and D-LI-05 on a separately approved host, and a missing or nonpassing fixture always stops. P5.1b (real Qwen3.8 2B Q6_K calibration) requires P5.1a PASS, P1.1 verified identity, a P1.2 CPU reference for that calibration graph, P3.2a admission and a minimal packed device operator path (P4.1 plus the calibration backend brought up in P5.1b, not depending on P5.2). P5.2 adds general backend coverage, transfer, split plan and primary. P6.1 needs P0–P4 results including actual measurements and measured P5 including the same-cell P5.2 primary qualification (GPU-only product inference and D-LI-06 resolved for the GPU requirement; the CPU is a test-phase oracle only, with no CPU product backend, serving or fallback; RAM/SSD staging is allowed).

| Sub-sprint | Brief | Depends on | Owner role (to be assigned) | Reviewer role (separate session) | Effort | Observable pass |
| --- | --- | --- | --- | --- | --- | --- |
| P4.1a checked descriptors and layout | [P4.1](sprints/01-packed-operators.md) | P0, P1.1, P3.1a, P3.2a | engine writer | independent engine auditor | S | Every descriptor negative rejected before read; identity stable |
| P4.1b quant kernels and bounded scratch | [P4.1](sprints/01-packed-operators.md) | P4.1a | engine writer | independent engine auditor | M | Oracle parity per declared family; scratch bound enforced |
| P4.2a tier plan, routes and read-ahead | [P4.2](sprints/02-residency-policy.md) | P1.2, P3.2a, P4.1 audited, D-LI-02 (blocking parent decision, `local-inference-2026`) | engine writer | independent placement auditor | M | Plan precedes allocation; ledger and counters reconcile |
| P4.2b cancellation, spill and fallback-or-reject | [P4.2](sprints/02-residency-policy.md) | P4.2a, D-LI-02 (blocking parent decision, `local-inference-2026`) | engine writer | independent placement auditor | M | Cancel/spill visible; no silent precision or layout change |

## Gates, roles and design inputs

The writer executes and the separate reviewer re-runs tests and reads artifacts; the writer is never the only validator. This package records no assignments and no signoff. No install, download, model read, device or driver action; any later hardware work starts from the P0 safety gate and the project's pre-run checklist. Design inputs are the checkpoints named in the [proposal](proposal.md): Qwen4 35B-A3B as primary daily tool/long context; Muse Glimmer 30B dense or Inkling-2-Mini as second graph; Ling as the small-hybrid isolator and the Qwen3.8 2B Q6_K graph for calibration, with a compact Qwen3 a separate candidate; Flash-Next and DeepSeek as beyond-memory reject cases, with the 2/5 partial plan separate. Header evidence proves none of completeness, fit, pairing or usable context.
