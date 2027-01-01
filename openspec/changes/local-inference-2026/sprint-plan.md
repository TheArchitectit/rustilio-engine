# Sprint plan — local inference 2026

**State:** proposed, planning only. Not in the active queue, not authorized, not
started. Every task in [`tasks.md`](tasks.md) is unchecked.
**Work queue:** [`tasks.md`](tasks.md). A checked box requires linked evidence at the
reviewed revision and independent audit; it cannot itself prove completion.
**Briefs:** [`sprints/`](sprints/) plus the child change plans under
`../product-*/`. Each child brief is a self-contained runbook.
**Evidence rules:** [`specs/release-evidence/spec.md`](specs/release-evidence/spec.md)
and [`design.md`](design.md) Sec.workload contracts.

## Route

The umbrella groups 14 child sprints into 13 numbered stages. Stage 01 covers
both P0 briefs. Every child brief defines two sub-sprints (28 total). These child
sprints and their sub-sprints are the dependency nodes, never whole phases; the
stage numbers order the table, not the schedule. The table
separates design from execution in P3 and stock fixture from calibration in P5.1
because those sub-sprints have different prerequisites.
Links to child briefs and capability specs resolve at the final tree; a missing
child file is a planning gap, not permission to collapse the capability.

| Sprint | Phase.sub | Capability | Child change plan | Sprint brief | Capability spec | Depends on | Exit gate |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 01 | P0.1 | `baseline-ledger` | [`../product-evidence/sprint-plan.md`](../product-evidence/sprint-plan.md) | [`sprints/01-portfolio-review.md`](sprints/01-portfolio-review.md), [`../product-evidence/sprints/01-baseline-ledger.md`](../product-evidence/sprints/01-baseline-ledger.md) | [`../product-evidence/specs/baseline-ledger/spec.md`](../product-evidence/specs/baseline-ledger/spec.md) | — | Ledger, manifest and contracts reviewed |
| 01 | P0.2 | `gate-integrity` | [`../product-evidence/sprint-plan.md`](../product-evidence/sprint-plan.md) | [`sprints/01-portfolio-review.md`](sprints/01-portfolio-review.md), [`../product-evidence/sprints/02-gate-integrity.md`](../product-evidence/sprints/02-gate-integrity.md) | [`../product-evidence/specs/gate-integrity/spec.md`](../product-evidence/specs/gate-integrity/spec.md) | P0.1 schema | Tri-state gates and safety envelope reviewed |
| 02 | P1.1 | `artifact-lifecycle` | [`../product-core/sprint-plan.md`](../product-core/sprint-plan.md) | [`../product-core/sprints/01-artifact-lifecycle.md`](../product-core/sprints/01-artifact-lifecycle.md) | [`../product-core/specs/artifact-lifecycle/spec.md`](../product-core/specs/artifact-lifecycle/spec.md) | all P0 (P0.1, P0.2), D-LI-03 | Whole-file identity and adapter contract |
| 03 | P1.2 | `graph-state` | [`../product-core/sprint-plan.md`](../product-core/sprint-plan.md) | [`../product-core/sprints/02-graph-state.md`](../product-core/sprints/02-graph-state.md) | [`../product-core/specs/graph-state/spec.md`](../product-core/specs/graph-state/spec.md) | P1.1, P3.2a contract, D-LI-02 (phased 2026-12-28) | Phase 1: one owned Qwen3.8 2B Q6_K graph with an independent CPU oracle; later phases add model support one graph at a time |
| 04 | P2.1 | `text-contract` | [`../product-loopback/sprint-plan.md`](../product-loopback/sprint-plan.md) | [`../product-loopback/sprints/01-text-contract.md`](../product-loopback/sprints/01-text-contract.md) | [`../product-loopback/specs/text-contract/spec.md`](../product-loopback/specs/text-contract/spec.md) | P1.2, P3.2a admission, D-LI-04 | Golden text, reasoning and tool traces |
| 05 | P2.2 | `request-lifecycle` | [`../product-loopback/sprint-plan.md`](../product-loopback/sprint-plan.md) | [`../product-loopback/sprints/02-request-lifecycle.md`](../product-loopback/sprints/02-request-lifecycle.md) | [`../product-loopback/specs/request-lifecycle/spec.md`](../product-loopback/specs/request-lifecycle/spec.md) | P1.2, P3.2a, P2.1, D-LI-04 | Overlap, cancel, isolation and bounds |
| 06 | P3.1a | `matched-benchmark` (method) | [`../product-measurement/sprint-plan.md`](../product-measurement/sprint-plan.md) | [`../product-measurement/sprints/01-matched-benchmark.md`](../product-measurement/sprints/01-matched-benchmark.md) | [`../product-measurement/specs/matched-benchmark/spec.md`](../product-measurement/specs/matched-benchmark/spec.md) | P0.1a baseline pin, P0.1b contracts | Methodology fixed before results |
| 06 | P3.1b | `matched-benchmark` (execution) | [`../product-measurement/sprint-plan.md`](../product-measurement/sprint-plan.md) | [`../product-measurement/sprints/01-matched-benchmark.md`](../product-measurement/sprints/01-matched-benchmark.md) | [`../product-measurement/specs/matched-benchmark/spec.md`](../product-measurement/specs/matched-benchmark/spec.md) | P1.2, P3.1a, P3.2a | Raw paired samples per path |
| 07 | P3.2a | `resource-accounting` (contract) | [`../product-measurement/sprint-plan.md`](../product-measurement/sprint-plan.md) | [`../product-measurement/sprints/02-resource-accounting.md`](../product-measurement/sprints/02-resource-accounting.md) | [`../product-measurement/specs/resource-accounting/spec.md`](../product-measurement/specs/resource-accounting/spec.md) | P0.1b manifest and contracts | Written algebra, admission contract and fail-before-allocation |
| 07 | P3.2b | `resource-accounting` (measurement) | [`../product-measurement/sprint-plan.md`](../product-measurement/sprint-plan.md) | [`../product-measurement/sprints/02-resource-accounting.md`](../product-measurement/sprints/02-resource-accounting.md) | [`../product-measurement/specs/resource-accounting/spec.md`](../product-measurement/specs/resource-accounting/spec.md) | P1.2, P3.2a, P4.1 | Measured counters and step function |
| 08 | P4.1 | `packed-operators` | [`../product-efficiency/sprint-plan.md`](../product-efficiency/sprint-plan.md) | [`../product-efficiency/sprints/01-packed-operators.md`](../product-efficiency/sprints/01-packed-operators.md) | [`../product-efficiency/specs/packed-operators/spec.md`](../product-efficiency/specs/packed-operators/spec.md) | P1.1, P3.1a, P3.2a (parallel to P1.2) | Packed parity; bounded scratch |
| 09 | P4.2 | `residency-policy` | [`../product-efficiency/sprint-plan.md`](../product-efficiency/sprint-plan.md) | [`../product-efficiency/sprints/02-residency-policy.md`](../product-efficiency/sprints/02-residency-policy.md) | [`../product-efficiency/specs/residency-policy/spec.md`](../product-efficiency/specs/residency-policy/spec.md) | P1.2, P4.1, P3.2a | Exercised tier plan and read-ahead |
| 10 | P5.1a | `device-qualification` (stock fixture) | [`../product-accelerator/sprint-plan.md`](../product-accelerator/sprint-plan.md) | [`../product-accelerator/sprints/01-device-qualification.md`](../product-accelerator/sprints/01-device-qualification.md) | [`../product-accelerator/specs/device-qualification/spec.md`](../product-accelerator/specs/device-qualification/spec.md) | P0.2a gate schema, D-LI-05 | Stock fixture matches CPU on a qualified device |
| 10 | P5.1b | `device-qualification` (calibration parity) | [`../product-accelerator/sprint-plan.md`](../product-accelerator/sprint-plan.md) | [`../product-accelerator/sprints/01-device-qualification.md`](../product-accelerator/sprints/01-device-qualification.md) | [`../product-accelerator/specs/device-qualification/spec.md`](../product-accelerator/specs/device-qualification/spec.md) | P5.1a PASS, P1.1, P1.2 CPU reference, P3.2a, P4.1 plus calibration backend | Real calibration path matches its CPU reference |
| 11 | P5.2 | `accelerated-inference` | [`../product-accelerator/sprint-plan.md`](../product-accelerator/sprint-plan.md) | [`../product-accelerator/sprints/02-accelerated-inference.md`](../product-accelerator/sprints/02-accelerated-inference.md) | [`../product-accelerator/specs/accelerated-inference/spec.md`](../product-accelerator/specs/accelerated-inference/spec.md) | P5.1b PASS, P4, P1.2 | General backend coverage (not interchangeable; no second userspace backend to select); rollback, transfer, split plan and the same-cell primary qualification, mandatory before P6.1 |
| 12 | P6.1 | `release-readiness` | [`../product-release/sprint-plan.md`](../product-release/sprint-plan.md) | [`../product-release/sprints/01-release-readiness.md`](../product-release/sprints/01-release-readiness.md) | [`../product-release/specs/release-readiness/spec.md`](../product-release/specs/release-readiness/spec.md) | P0–P4 measurements; measured P5 including the same-cell P5.2 primary (D-LI-06 resolved: GPU-only product inference) | PASS on every ratified threshold; otherwise FAIL/NOT_RUN |
| 13 | P6.2 | `expansion-qualification` | [`../product-release/sprint-plan.md`](../product-release/sprint-plan.md) | [`../product-release/sprints/02-expansion-qualification.md`](../product-release/sprints/02-expansion-qualification.md) | [`../product-release/specs/expansion-qualification/spec.md`](../product-release/specs/expansion-qualification/spec.md) | P6.1 PASS, separate gates | P6.2a second graph mandatory for a platform claim; P6.2b each expansion separate |

Cross-cutting capability: [`specs/release-evidence/spec.md`](specs/release-evidence/spec.md)
applies to P6.1, P6.2a and P6.2b.

## Execution order

This is dependency order, not numeric phase order.

| Step | Work | Can run in parallel with | Blocking dependency |
| --- | --- | --- | --- |
| 1 | P0.1 and P0.2 | P0.2's gate reading can start with P0.1 | — |
| 2 | P1.1 artifact lifecycle | P3.1a method design, P3.2a contract design | all P0 |
| 3 | P3.1a benchmark method | P0.2b, P3.2a, P1.1 | P0.1a pin, P0.1b contracts |
| 4 | P3.2a resource contract | P0.2b, P3.1a, P1.1 | P0.1b manifest and contracts |
| 5 | P1.2 graph state (Phase 1) | P4.1 packed operators (Phase 1) | P1.1, P3.2a contract, D-LI-02 phased 2026-12-28 |
| 6 | P4.1 packed operators | P1.2 | P1.1, P3.1a, P3.2a (both consume the Phase 1 model) |
| 7 | P3.1b benchmark execution | P3.2b once P4.1 exists | P1.2, P3.1a, P3.2a |
| 8 | P3.2b resource measurement | P3.1b | P1.2, P3.2a, P4.1 |
| 9 | P4.2 residency policy | — | P1.2, P4.1, P3.2a |
| 10 | P2 text and request lifecycle | P5.1a if a host is approved | P1.2, P3.2a admission, D-LI-04 |
| 11 | P5.1a stock fixture | P1.2, P4.x, P2 | P0.2a gate schema and a separately approved host (D-LI-05) |
| 12 | P5.1b calibration parity | — | P5.1a PASS, P1.1, P1.2 CPU reference, P3.2a, P4.1 plus calibration backend |
| 13 | P5.2 accelerated inference | P6.1 preparation | P5.1b PASS, P4, P1.2 |
| 14 | P6.1 release readiness | P6.2 only after core evidence is frozen | P0–P4 actual measurements; measured P5 including the same-cell P5.2 primary qualification |
| 15 | P6.2 expansion qualification | — | P6.1 PASS, its own gates |

P3 measurements repeat for each path when it becomes available. A CPU result
does not satisfy a packed, tiered or device cell. P3.1a methodology (after the
P0.1a pin and P0.1b contracts) and P3.2a resource contract (after P0.1b) run in
parallel with P0.2 and P1.1; P1.1 itself still waits for all P0. P3.1b execution
starts only after P1.2 produces a real graph; P3.2b measurement starts only after
P1.2 and P4.1. P1.2 does not wait for measured P3.2b, and P4.1 does not wait for
P1.2.

## Why this order

- **P0 first.** A target, oracle, identity and gate that are not pinned first
  become post-result rationalisations.
- **Resource contract and benchmark design before optimization.** Residency and
  operator work without a declared byte algebra and method cannot be judged.
- **Graph before packing or residency.** Operators and tiers are chosen from the
  graph and state contract, not guessed from a family name.
- **Residency last in P4.** Tier policy needs packed operators and the graph to
  know what is movable.
- **Serving after graph and admission.** Text and request lifecycle need a real
  graph and an admission/context unit.
- **Device independent, not early.** P5.1a depends only on the P0.2a gate schema
  and a safe host, so it can run alongside core work without joining the critical
  path. A missing or nonpassing stock fixture stops the device row; nothing is
  substituted or compiled in its place. P5.1b needs the core contracts and the
  P4.1 calibration path, so it joins the critical path after P5.1a PASS.
- **Single miss is terminal.** A ratified-threshold or deterministic-parity miss
  is FAIL with the result preserved. There is no "after two attempts" pivot and
  no implicit model or envelope change; only a new explicit owner decision and a
  new baseline may change the primary model or the hardware envelope.
- **Release last.** P6.1 is false until actual measurements and the measured P5
  result including the same-cell P5.2 primary exist; P6.2 never rides on P6.1's
  gate.

## Decision gates

| ID | Decision | Default if undecided | Blocks |
| --- | --- | --- | --- |
| D-LI-01 | Ratify or replace H-DD-01..12 and the hardware envelope | Hypotheses remain unratified; no release claim | Feasibility only (H-DD-04); P6.1 (H-DD-01..03, 05..09, 12); P6.2a (H-DD-11); P6.2b (H-DD-10) |
| D-LI-02 | Ratify Qwen4 as primary daily target and Muse or Inkling as second graph — **phased 2026-12-28**: Phase 1 is small-model-first; Qwen4 is the later daily primary and the second graph follows it | Phase 1: owned Qwen3.8 2B Q6_K as the first implementation vehicle, then cumulative model support; Qwen4 primary and Muse/Inkling are later phases; no substitution without a record | P1.2, P4.2, P6.1, P6.2a |
| D-LI-03 | Authorize whole-artifact ingest and digest for a named owned object | Header-coverage only; stop at sparse evidence | P1.1 full gate |
| D-LI-04 | Ratify admission and context tier (8k primary / 32k stress) — **RATIFIED 2026-12-27** (owner) | No admission contract; P2 stays not run | P2 (P2.1, P2.2) |
| D-LI-05 | Approve GPU host, window and safety prerequisites | No device run; the P5.1a and P5.1b rows stay NOT_RUN | P5.1a, P5.1b |
| D-LI-06 | Decide whether a release claim includes a GPU envelope (resolved 2026-12-27 for the GPU requirement only) | Resolved: product inference is GPU-only on open GGUF, so every release claim includes the GPU envelope and measured P5 including the same-cell P5.2 primary is required before P6.1; the CPU is a test-phase oracle only, with no CPU product backend, serving or fallback (RAM/SSD staging allowed) | P6.1 scope |
| D-LI-07 | Confirm the alternate kernel driver stays an independent HOLD | HOLD, not required, no driver work | Nothing |
| D-LI-08 | Ratify which expansions are claimed and in what order | None claimed; all NOT_RUN | P6.2 |
| D-LI-09 | Ratify packaging, versioning and redistribution terms | No package, no shipped weights | P6.1 packaging |
| D-LI-10 | Keep the parent active after P6.1 or archive | Keep active for P6.2 | Archive |

D-LI-04 is recorded inside P3.2a (task 7.6, the admission and context-tier
unit), so it blocks the P2 rows that consume that contract and does not block
P3.2a from starting; the sprint and execution-order tables here name it on P2.1
and P2.2 only.

**D-LI-04 RATIFIED by the owner 2026-12-27** (delegated plan authority): the
admission and context tier is **8k primary / 32k stress**, as P3.2a's resource
contract records it — consistent with the ratified H-DD-01 daily fit (8k) and
the 32k stress tier. P2.1 and P2.2 are unblocked on this decision; their other
dependencies (P1.2, SL-0011's acceptance) stand.

**Development order (2027-01-01).** [MiniCPM5](../minicpm5-packed-moe/findings.md) is first for engineering, Qwen3.8 2B remains the baseline, and Inkling-2-Mini follows. The older records describe release sequencing and candidate history; no second-graph qualification is implied.

**D-LI-02 candidate record (2026-12-28)** — Two further open-GGUF models are
prepped as possible future graphs and are recorded against D-LI-02 so a later
decision is made against written facts:
[`docs/MODEL-CANDIDATES.md`](../../../docs/MODEL-CANDIDATES.md). Bienenelfe-Mini
(11.9B/0.65B active, `bienenelfe1`, 262K) and MiniCPM5-15B-A2.5B
(15B/2.5B active, 524K, with a published DSpark drafter sidecar). This is a
record, not a substitution and not a ratification: D-LI-02 keeps its standing
default of Qwen4 primary with Muse preferred second, and no substitution happens
without a separate owner decision. The shortlist's own caveat is adopted as
written — either candidate inserts a second graph ahead of where this roadmap
puts one, which is P6.2a after the one-model P6.1. Two constraints travel with
the candidates and are binding if either is ever picked: Bienenelfe-Mini is
Apache 2.0, this project is research and any internal use is for research,
and all use of the model is subject to the end user's licence agreement with
the model's creator; the publisher's MiniCPM5 GGUF conversions need their
own identity and parity check
(a third party, Atomic Chat, reports its own BF16 GGUF matched the native
checkpoint at 387/589 sampled positions; the publisher's files were not measured).
No slice, task, requirement text, gate or work authorization is created by this
note, and no model run, download or adapter work is authorized by it. The
active test remains the staged Qwen3.8 2B Q6_K path.

An undecided gate is not a yes. Its default is the conservative outcome, and a
blocked row stays NOT_RUN with an owner. BLOCKED is workflow status only: a gate
result is PASS, FAIL or NOT_RUN, and a blocked row maps to NOT_RUN with a named
blocker, owner and expiry, never PASS. No D-LI decision is assumed by this plan:
a default is not a ratification, and a hypothesis is not sign-off.

Any miss of a ratified threshold is FAIL immediately. There is no retry-to-pass;
a changed experiment is recorded separately with its old and new values, and the
earlier result stays on record. A GPU FAIL never authorizes a CPU fallback or a
CPU/tiered release: the CPU is a test-phase oracle only, with no CPU product
backend, serving path or fallback, and P6.1 stays NOT_RUN. The independent stock
and same-cell nvdriver controls (D-REV-4) and the hardware/driver HOLD (H1) are
unchanged.

## Parallel work that is safe

- P3.1a method design after P0.1a/P0.1b and P3.2a contract design after P0.1b,
  both alongside P0.2 and P1.1; P1.1 itself waits for all P0. P3.1b after P1.2
  and P3.2b after P1.2 and P4.1.
- P1.2 after P1.1 and the P3.2a contract; P4.1 after P1.1, P3.1a and P3.2a,
  parallel to P1.2 and not dependent on it.
- P5.1a after the P0.2a gate schema on a separately approved host (D-LI-05), with
  no dependency on P0.1 or P1–P4; P5.1b after P5.1a PASS and its named core
  contracts.
- Documentation for a sprint lands with that sprint, not ahead of it.

Not parallel-safe: P4.2 before P4.1 or the P3.2a contract; P2 before P1.2 and
the admission contract; P5.1b before P5.1a PASS; P5.2 before P5.1b PASS; P6.1
before actual measurements.

## Plan revision — slice dependencies re-derived (2026-12-27)

Owner-delegated plan adjustment, 2026-12-27. The planning artifacts were rebuilt
so each numbered slice is a self-contained claimable work unit, and the registry
dependency edges were re-derived from blanket phase edges to the artifacts each
slice actually consumes.

- **GPU-only product inference and D-LI-06 (2026-12-27)** — Policy update:
  product inference is GPU-only on open GGUF; the CPU is a test phase only
  (fixtures, prototypes, independent oracle), with no CPU product backend,
  serving or fallback, while RAM/SSD staging is allowed. D-LI-06 is resolved
  for the GPU requirement only: every release claim includes the GPU envelope,
  so measured P5 including the same-cell P5.2 primary qualification (P5.1a,
  P5.1b and P5.2 tasks 11.1–11.8) is required before P6.1. P6.2a remains a
  separate release-envelope rerun on the GPU product path against the
  independent CPU oracle, consuming no credit from the P5.2 second graph
  (O-REV-1). The stock and same-cell nvdriver controls (D-REV-4), the
  single-GPU bare-metal safety envelope and the hardware/driver HOLD (H1) are
  preserved. In the registry, SL-0018 (P6.1) now also depends on SL-0017
  (P5.2), which carries SL-0016 and SL-0015 transitively. No task box was
  ticked and this note authorizes no execution.
- **O-REV-11 (slice dependency re-derivation, 2026-12-27)** — The registry
  ([`../../slices/registry.jsonl`](../../slices/registry.jsonl)) no longer makes
  SL-0009 (P3.1a), SL-0011 (P3.2a) and SL-0015 (P5.1a) depend on the whole of
  P0. Each edge now names the artifact it supplies in `dep_notes`: P3.1a consumes
  the P0.1a baseline pin and the P0.1b workload contracts; P3.2a consumes the
  P0.1b manifest identity tuple and workload classes; P5.1a consumes only the
  P0.2a tri-state gate schema, because its host approval is D-LI-05, not a P0
  artifact. Every remaining edge is a true consumed-artifact edge, and a true
  dependency was never loosened to force parallelism. The rationale: the blanket
  all-P0 edge serialized the whole product behind the P0 block, while the
  collaboration tooling (the shared slice ledger and per-slice claims) exists
  precisely so independent slices are claimed and worked in parallel. No
  requirement text or id changed, no task box was ticked, and this note
  authorizes no execution. The per-slice scope lives in
  [`../../slices/requirement-map.md`](../../slices/requirement-map.md) and
  [`../../slices/slice-scope.md`](../../slices/slice-scope.md), and the parallel
  lanes are generated at any time by `scripts/slices-tracker.py` into
  [`../../slices/tracking.md`](../../slices/tracking.md).

## Roles, branch and audit policy

- **Planning package:** proposed only. No implementation, hardware, model run,
  download, CI dispatch, service change or commit is authorized by this plan.
- **Future execution:** one branch per sprint, writer and independent auditor
  separate, lead as the only committer. The repository rules in
  [`openspec/SPRINTS.md`](../../SPRINTS.md) apply when a sprint is actually
  claimed.
- **Evidence:** every claim is measured / inspected / inferred / unverified with
  its command or path. No unqualified support claim in any diff.
- **Stop conditions are outcomes.** A failed gate is recorded, never retried
  into green or weakened.

## Definition of done for the change

The parent change is archivable only when every P0–P6.1 row has a PASS, FAIL or
NOT_RUN disposition with evidence (a NOT_RUN naming an owner and expiry), P6.2
has its own dispositions (P6.2a second graph and P6.2b each separate expansion),
every parity row in [`traceability.md`](traceability.md) has a child capability
and gate, and the release-evidence requirements are satisfied by the bundle.
P6.1 is a GPU-only one-model milestone and is PASS only when every ratified
threshold returns PASS and measured P5 including the same-cell P5.2 primary
qualification is recorded; a platform claim additionally requires P6.2a. P6.2
completion is not required to archive the core, but it may not be silently
dropped.

## Non-claims

The plan does not prove fit, context, quality, performance, tiering, read-ahead,
device execution or release. It proposes the order in which those could be
proven. No D-LI decision is assumed except the GPU-requirement resolution of
D-LI-06 (product inference is GPU-only and measured P5 including the same-cell
P5.2 primary is required before P6.1); the remaining D-LI decisions stay
undecided. The 12 tok/s decode figure is an early feasibility hypothesis, not
the daily target. The registry entry authorizes nothing.
