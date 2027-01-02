# Execution plan — local inference 2026

This is the work queue for the parent change. Every box is unchecked: this
package plans work and authorizes none of it. A child sprint brief is the
runbook; a capability spec is the requirement delta. A box may be checked only
by the sprint that produced its evidence, in the same diff as that evidence.

Read in this order:

1. [`proposal.md`](proposal.md) — scope and non-claims.
2. [`design.md`](design.md) — architecture, critical path, hypotheses, pivots.
3. [`sprint-plan.md`](sprint-plan.md) — order, dependencies and decision gates.
4. [`traceability.md`](traceability.md) — parity and expansion mapping.
5. The child change, sprint brief and capability spec for the sprint assigned.

Rules:

- Planning and evidence work only until a child sprint is separately authorized.
  No implementation is authorized by this file.
- LLMs stay off. No model load, no hardware window, no driver install or load,
  no device reset, no download, no CI dispatch, no service change.
- Every gate is PASS, FAIL or NOT_RUN with owner, reason and expiry. NOT_RUN is
  not green. BLOCKED is a workflow status only and maps to a gate record of
  NOT_RUN with a named blocker, owner and expiry; a gate result is never
  BLOCKED, and no owner, reason or expiry is invented.
- Any miss of a ratified threshold or deterministic parity requirement is FAIL
  immediately. No retry-to-pass; a changed experiment is recorded separately
  with its old and new values and the earlier result stays on record.
- Evidence is labelled measured / inspected / inferred / unverified. A document
  is not a measurement.
- Thresholds in `design.md` are hypotheses until D-LI-01 ratifies them. No D-LI
  decision is assumed, and a hypothesis is not sign-off.
- The alternate driver is a separate self-authorized track: no task here requires it, and no
  negative driver test runs on a device.

## Status

| Sprint | Phase.sub | Capabilities | Child change | Depends on | State |
| --- | --- | --- | --- | --- | --- |
| 01 | P0.1 | `baseline-ledger` | [`product-evidence`](../product-evidence/sprint-plan.md) | — | proposed, not started |
| 01 | P0.2 | `gate-integrity` | [`product-evidence`](../product-evidence/sprint-plan.md) | P0.1 schema | proposed, not started |
| 02 | P1.1 | `artifact-lifecycle` | [`product-core`](../product-core/sprint-plan.md) | all P0 (P0.1 and P0.2), D-LI-03 | proposed, not started |
| 03 | P1.2 | `graph-state` | [`product-core`](../product-core/sprint-plan.md) | P1.1, P3.2a contract, D-LI-02 | proposed, not started |
| 04 | P2.1 | `text-contract` | [`product-loopback`](../product-loopback/sprint-plan.md) | P1.2, P3.2a admission | proposed, not started |
| 05 | P2.2 | `request-lifecycle` | [`product-loopback`](../product-loopback/sprint-plan.md) | P1.2, P3.2a, P2.1 | proposed, not started |
| 06 | P3.1a | `matched-benchmark` (methodology design) | [`product-measurement`](../product-measurement/sprint-plan.md) | all P0 | proposed, not started |
| 06 | P3.1b | `matched-benchmark` (execution) | [`product-measurement`](../product-measurement/sprint-plan.md) | P1.2, P3.1a | proposed, not started |
| 07 | P3.2a | `resource-accounting` (contract design) | [`product-measurement`](../product-measurement/sprint-plan.md) | all P0 | proposed, not started |
| 07 | P3.2b | `resource-accounting` (measurement) | [`product-measurement`](../product-measurement/sprint-plan.md) | P1.2, P3.2a, P4.1 | proposed, not started |
| 08 | P4.1 | `packed-operators` | [`product-efficiency`](../product-efficiency/sprint-plan.md) | P1.1, P3.1a, P3.2a (parallel to P1.2) | proposed, not started |
| 09 | P4.2 | `residency-policy` | [`product-efficiency`](../product-efficiency/sprint-plan.md) | P1.2, P4.1, P3.2a | proposed, not started |
| 10 | P5.1a | `device-qualification` (stock fixture) | [`product-accelerator`](../product-accelerator/sprint-plan.md) | all P0, D-LI-05 | proposed, not started |
| 10 | P5.1b | `device-qualification` (calibration parity) | [`product-accelerator`](../product-accelerator/sprint-plan.md) | P5.1a PASS, P1.1, P1.2 CPU reference, P3.2a, P4.1 plus calibration backend | proposed, not started |
| 11 | P5.2 | `accelerated-inference` | [`product-accelerator`](../product-accelerator/sprint-plan.md) | P5.1b PASS, P4, P1.2 | proposed, not started |
| 12 | P6.1 | `release-readiness` | [`product-release`](../product-release/sprint-plan.md) | P0–P4 measurements; measured P5 including the same-cell P5.2 primary (D-LI-06 resolved: GPU-only product inference) | proposed, not started |
| 13 | P6.2 | `expansion-qualification` | [`product-release`](../product-release/sprint-plan.md) | P6.1 PASS, separate gates | proposed, not started |

## Sprint 01 — portfolio review and baseline ledger

Parent brief: [`sprints/01-portfolio-review.md`](sprints/01-portfolio-review.md).
Child briefs:
[`../product-evidence/sprints/01-baseline-ledger.md`](../product-evidence/sprints/01-baseline-ledger.md),
[`../product-evidence/sprints/02-gate-integrity.md`](../product-evidence/sprints/02-gate-integrity.md).

### P0.1 Baseline ledger and workload contracts

- [ ] 1.1.1 Pin `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` as the planning baseline; record `258b785db9ba3a2cedd95996c3157655021e5675` as review
      documentation only. List divergent historical refs (`gh/queue-wave2`,
      `gh/openspec-automated-run`, `gh/openspec-overnight`) with the reason each
      is history, not a merge candidate.
- [ ] 1.1.2 Record the overlapping-file set between the baseline and the wave
      branches and state that no automatic merge is safe; assign each overlap a
      by-file disposition in the ledger.
- [ ] 1.1.3 Freeze the portfolio manifest with `(dev, ino, len, mtime/ctime,
      whole-file SHA-256 when measured, header-coverage state)` per asset and
      collapse hardlink aliases to one budget.
- [ ] 1.1.4 Write one workload contract per class: quality oracle, performance
      targets before results, reference provenance, declared context floor and
      ceiling, sidecar pairing state, owner and expiry.
- [ ] 1.1.5 Record the rejected and historical assets (partial DeepSeek shard
      set, prototype Qwen3.6-35B pin, derived trunk carrier) so none can be
      cited as a base.
- [ ] 1.1.6 Ratify or replace the design hypotheses H-DD-01..12 and the
      hardware envelope; record the decision ID and the old/new values.

### P0.2 Gate integrity and tri-state dispositions

- [ ] 1.2.1 Build the gate registry with PASS / FAIL / NOT_RUN, an owner, a
      reason and an expiry for every NOT_RUN row.
- [ ] 1.2.2 Make gate matching reproducible: match the line the code actually
      prints (for example `atol=0.00001`), not an intended spelling; prove a
      doctored line fails.
- [ ] 1.2.3 Pin `rust-version` or record the exact toolchain policy; check that
      local and lane Clippy classes agree.
- [ ] 1.2.4 Confirm `.guardrails/scope.json` repeats the baseline skip
      directories and that size overrides remain visible warnings, not skips.
- [ ] 1.2.5 Record the safety envelope: LLMs off, pre-GPU checklist, no driver
      action outside an authorized disposable guest, never test negatives on a
      device, no download.
- [ ] 1.2.6 Independent audit of 1.1 and 1.2 against the files, not the
      writer's reasoning; record PASS, PASS WITH FINDINGS or FAIL.

Gate: strict OpenSpec validation passes; every manifest row and gate row has an
owner; no unlabelled claim; audit verdict recorded.

## Sprint 02 — artifact lifecycle

Child plan: [`../product-core/sprint-plan.md`](../product-core/sprint-plan.md).
Brief:
[`../product-core/sprints/01-artifact-lifecycle.md`](../product-core/sprints/01-artifact-lifecycle.md).
Spec:
[`../product-core/specs/artifact-lifecycle/spec.md`](../product-core/specs/artifact-lifecycle/spec.md).

Entry: all P0 (P0.1 and P0.2) ratified; artifact ingest authorized for the exact
object. P3.1a and P3.2a design run in parallel with P1.1 and are not P1.1 entry
requirements.

- [ ] 2.1 Ingest one exact complete artifact under an authorized path; record
      whole-file SHA-256, length and stable identity.
- [ ] 2.2 Hold the verified descriptor for the run or compare `(dev, ino, len)`
      on reopen; reject a same-size, same-time different inode in a test.
- [ ] 2.3 Verify shard joins and tensor counts for a multi-shard set before any
      load; a mismatch fails closed.
- [ ] 2.4 Compare tensor-level types against the file-type label and filename;
      record every mixed-type tensor.
- [ ] 2.5 State the native and GGUF adapter contract, including missing-tensor,
      unknown-type and partial-set failure.
- [ ] 2.6 Prove transaction/rollback: a failed ingest leaves no half-verified
      artifact and no stale identity.

Gate: one whole-file-identity-verified artifact loads its index and one bounded
operator through the adapter; all mismatch paths fail closed.

## Sprint 03 — graph state

Child plan: [`../product-core/sprint-plan.md`](../product-core/sprint-plan.md).
Brief:
[`../product-core/sprints/02-graph-state.md`](../product-core/sprints/02-graph-state.md).
Spec: [`../product-core/specs/graph-state/spec.md`](../product-core/specs/graph-state/spec.md).

Entry: P1.1 identity and adapter contract; the P3.2a resource and admission
contract (design), not measured P3.2b; D-LI-02.

- [ ] 3.1 Separate immutable model state from request-owned mutable state in the
      adapter and runtime contract.
- [ ] 3.2 Match operators to declared capability, tensor layout and quant; an
      unmatched operator fails visibly.
- [ ] 3.3 Build the independent same-artifact reference for the chosen graph;
      100% exact deterministic tokens, stops and EOS, with task/tool quality and
      finite logits scored separately under predeclared tolerances; any mismatch
      is FAIL.
- [ ] 3.4 Prove Qwen4's hybrid recurrent + attention + sparse FFN visit schedule
      on a bounded real prefix.
- [ ] 3.5 Prove a second, materially different owned graph contract (Muse
      windowed dense or Inkling loop/SWA) on the same operator and state
      contract.
- [ ] 3.6 Prove no cross-request state leak and clean rollback on mid-request
      failure.

Gate: two graph contracts (primary hybrid plus a materially different contrast
graph) produce deterministic reference-matched bounded output through one
runtime; no graph-specific runtime clone.

## Sprint 04 — text contract

Child plan:
[`../product-loopback/sprint-plan.md`](../product-loopback/sprint-plan.md).
Brief:
[`../product-loopback/sprints/01-text-contract.md`](../product-loopback/sprints/01-text-contract.md).
Spec:
[`../product-loopback/specs/text-contract/spec.md`](../product-loopback/specs/text-contract/spec.md).

Entry: Sprint 03; admission/context contract from P3.2a.

- [ ] 4.1 Pin template, BOS/EOS family, stop strings and reasoning boundaries
      per family.
- [ ] 4.2 Prove a structured tool call with exact argument fidelity and the stop
      after the tool block.
- [ ] 4.3 Run the malformed-input matrix: bad role, bad schema, split chunk,
      oversized body, unknown field; declared errors, no panic.
- [ ] 4.4 Run SSE and JSON differential traces on the same request; finish
      reason and usage agree.
- [ ] 4.5 Record API/SDK limits (routes, methods, body size, count-token, auth
      boundary) and the local-only access default.

Gate: golden traces pass for text, reasoning boundary and tool call; malformed
inputs produce declared errors.

## Sprint 05 — request lifecycle

Child plan:
[`../product-loopback/sprint-plan.md`](../product-loopback/sprint-plan.md).
Brief:
[`../product-loopback/sprints/02-request-lifecycle.md`](../product-loopback/sprints/02-request-lifecycle.md).
Spec:
[`../product-loopback/specs/request-lifecycle/spec.md`](../product-loopback/specs/request-lifecycle/spec.md).

Entry: Sprint 03; P3.2a admission contract; Sprint 04 transport paths.

- [ ] 5.1 Implement a bounded queue and declared overload response; no unbounded
      growth.
- [ ] 5.2 Prove cancellation stops an in-flight decode within the declared
      bound and releases state.
- [ ] 5.3 Prove per-session isolation with interleaved requests; no output or
      state crosses sessions.
- [ ] 5.4 Prove backpressure and slow-client behaviour without dropping a
      committed response silently.
- [ ] 5.5 Record effective slots and recovery after a failed request.

Gate: overlap, cancellation, isolation, queue bounds and recovery measured; no
claim without those cases.

## Sprint 06 — matched benchmark

Child plan:
[`../product-measurement/sprint-plan.md`](../product-measurement/sprint-plan.md).
Brief:
[`../product-measurement/sprints/01-matched-benchmark.md`](../product-measurement/sprints/01-matched-benchmark.md).
Spec:
[`../product-measurement/specs/matched-benchmark/spec.md`](../product-measurement/specs/matched-benchmark/spec.md).

Entry: P3.1a — all P0 targets. P3.1b — P1.2 first real graph and the P3.1a
method fixed. Tasks 6.1 and the pairing method in 6.4 are P3.1a design; 6.2,
6.3, 6.5 and 6.6 are P3.1b execution and run only after P1.2.

- [ ] 6.1 Declare cells, thresholds, sample counts, the fixed corpus, the
      independent same-artifact reference and separate task/tool and logit
      tolerances before the first run. A missing matched reference is a
      workflow BLOCKED; the gate record is NOT_RUN with the missing field,
      blocker, owner and expiry, never PASS.
- [ ] 6.2 Record cold/warm page state and cached/uncached prompt state per
      sample.
- [ ] 6.3 Measure prefill, TTFT, actual decode from emitted tokens and
      p50/p95/p99; keep raw samples.
- [ ] 6.4 Pair every comparison at identical model, quant, backend, settings,
      context and hardware; label one-sided results non-comparative.
- [ ] 6.5 Repeat each cell for each available path (CPU, packed, tiered, device).
- [ ] 6.6 Run quality through every cell; any deterministic token shift from the
      independent same-artifact reference fails the cell. Logit and task/tool
      tolerances never cover a token stream, stop or EOS.

Gate: P3.1a — methodology fixed before results; P3.1b — raw paired samples
exist; no post-hoc target.

## Sprint 07 — resource accounting

Child plan:
[`../product-measurement/sprint-plan.md`](../product-measurement/sprint-plan.md).
Brief:
[`../product-measurement/sprints/02-resource-accounting.md`](../product-measurement/sprints/02-resource-accounting.md).
Spec:
[`../product-measurement/specs/resource-accounting/spec.md`](../product-measurement/specs/resource-accounting/spec.md).

Entry: P3.2a — all P0 workload contracts; starts with P1.1 and P3.1a. P3.2b —
P1.2 real graph and P4.1 packed operators. Tasks 7.1, 7.2, 7.4 and 7.6 are the
P3.2a contract; 7.3 and 7.5 are P3.2b measurement.

- [ ] 7.1 Define the algebra for resident, active, request state, model state,
      scratch, logical and physical bytes.
- [ ] 7.2 Define memory and I/O counters per tier and the read-ahead/bank-hit
      fields.
- [ ] 7.3 Measure the long-context state step function at floor, mid and
      ceiling.
- [ ] 7.4 Make admission fail before allocation when the declared plan exceeds
      the envelope.
- [ ] 7.5 Prove every overflow, spill and fallback is visible; no silent
      precision or context reduction.
- [ ] 7.6 Ratify the admission and context-tier unit.

Gate: P3.2a — a written plan and an over-budget request that fails before
allocating; P3.2b — measured counters and step function for at least the daily
primary graph.

## Sprint 08 — packed operators

Child plan:
[`../product-efficiency/sprint-plan.md`](../product-efficiency/sprint-plan.md).
Brief:
[`../product-efficiency/sprints/01-packed-operators.md`](../product-efficiency/sprints/01-packed-operators.md).
Spec:
[`../product-efficiency/specs/packed-operators/spec.md`](../product-efficiency/specs/packed-operators/spec.md).

Entry: P1.1 tensor-level types; P3.1a methodology; P3.2a algebra. Runs in
parallel with P1.2 and does not depend on it.

- [ ] 8.1 Define packed per-tensor layout and the kernel conformance test
      against the CPU oracle.
- [ ] 8.2 Bound scratch per operator and per step; record the bound.
- [ ] 8.3 Cover the heterogeneous quant types present in the chosen assets.
- [ ] 8.4 Prove a mismatch between declared and actual layout fails closed.
- [ ] 8.5 Measure packed-path tokens and logits against the reference.

Gate: packed operator parity on the declared cells; scratch bounded; no silent
dequantisation change.

## Sprint 09 — residency policy

Child plan:
[`../product-efficiency/sprint-plan.md`](../product-efficiency/sprint-plan.md).
Brief:
[`../product-efficiency/sprints/02-residency-policy.md`](../product-efficiency/sprints/02-residency-policy.md).
Spec:
[`../product-efficiency/specs/residency-policy/spec.md`](../product-efficiency/specs/residency-policy/spec.md).

Entry: P1.2 graph; P4.1 packed operators; P3.2a algebra.

- [ ] 9.1 Define the GPU / RAM / SSD tier policy and the placement unit for
      weights, experts, KV and sidecars.
- [ ] 9.2 Record route locality and bank-hit traces for the active set.
- [ ] 9.3 Prove read-ahead with paired on/off or cold/warm samples.
- [ ] 9.4 Prove cancellation releases I/O and scratch within the declared bound.
- [ ] 9.5 Exercise spill, visible budget fallback and reject; no silent
      downgrade.
- [ ] 9.6 Run one beyond-memory cell under a declared plan.

Gate: an exercised tier plan with measured read-ahead; policy is explicit and
fails closed.

## Sprint 10 — device qualification (P5.1a stock fixture, P5.1b calibration parity)

Child plan:
[`../product-accelerator/sprint-plan.md`](../product-accelerator/sprint-plan.md).
Brief:
[`../product-accelerator/sprints/01-device-qualification.md`](../product-accelerator/sprints/01-device-qualification.md).
Spec:
[`../product-accelerator/specs/device-qualification/spec.md`](../product-accelerator/specs/device-qualification/spec.md).

Entry: P5.1a — all P0 safety and D-LI-05; a named GPU host and window;
independent of P1–P4. P5.1b — P5.1a PASS, P1.1 verified identity, a P1.2 CPU
reference for the calibration graph, P3.2a admission, and a minimal packed device
operator path (P4.1 plus the calibration backend brought up in P5.1b, not
P5.2).

### P5.1a — stock fixture

- [ ] 10.1 Record the safety prerequisites and authority before assignment
      (watchdog, power control, restart alerts, window).
- [ ] 10.2 Record device identity, driver and runtime versions, and observed
      compute capability.
- [ ] 10.3 Attempt the stock fixture on the stock stack without a driver swap;
      no driver-support claim is made from the attempt. A missing or nonpassing
      fixture always stops; it is never substituted or compiled.
- [ ] 10.4 Match the stock fixture path to the CPU reference on the device; no
      silent CPU fallback.

### P5.1b — real Qwen3.8 2B Q6_K calibration parity

- [ ] 10.5 Bring up the minimal packed device operator path for the calibration
      graph from P4.1; the calibration backend is brought up in P5.1b and does
      not depend on P5.2.
- [ ] 10.6 Match the real Qwen3.8 2B Q6_K calibration path to its P1.2 CPU
      reference on the device; no silent CPU fallback.
- [ ] 10.7 If P5.1a, verified identity, the P1.2 CPU reference, P3.2a admission
      or the P4.1 device path is absent, record NOT_RUN with a named blocker,
      owner and expiry; do not substitute a fixture or a different model.

Gate: P5.1a PASS only if a stock fixture matches CPU on a qualified device and a
missing or nonpassing fixture stops; P5.1b PASS only if the real calibration path
matches its P1.2 CPU reference. Either may stay NOT_RUN with an owner. Transfer,
the device envelope, the split plan and the primary are P5.2 work, not P5.1a or
P5.1b. The alternate driver remains HOLD and is not tested here.

## Sprint 11 — accelerated inference

Child plan:
[`../product-accelerator/sprint-plan.md`](../product-accelerator/sprint-plan.md).
Brief:
[`../product-accelerator/sprints/02-accelerated-inference.md`](../product-accelerator/sprints/02-accelerated-inference.md).
Spec:
[`../product-accelerator/specs/accelerated-inference/spec.md`](../product-accelerator/specs/accelerated-inference/spec.md).

Entry: P5.1a PASS and P5.1b PASS; P4 (P4.1 and P4.2); P1.2.

- [ ] 11.1 Prove the interchangeable backend contract selects explicitly and
      preserves outputs.
- [ ] 11.2 Cover the operator set needed by the daily primary on the device.
- [ ] 11.3 Measure the accelerated envelope and compare it to the independent
      CPU oracle and the declared product-path plan on identical settings.
- [ ] 11.4 Prove a device failure returns an error and never CPU output; there
      is no CPU product backend, serving path or fallback, and a GPU failure
      never authorizes a CPU or CPU/tiered release.
- [ ] 11.5 Record the rollback to the prior qualified backend.
- [ ] 11.6 Measure transfer and the device envelope for the primary cell.
- [ ] 11.7 Write the explicit multi-device split plan and rollback, or record
      multi-device as not attempted.
- [ ] 11.8 Qualify the daily primary model path on the device against its CPU
      reference. This same-cell P5.2 primary qualification is mandatory before
      P6.1 (D-LI-06 resolved for the GPU requirement); P5.2's second-graph
      device-path record is not P6.2a credit (O-REV-1).

Gate: device path is real-model correct and measurable; no fallback; rollback
proven; transfer measured; the split plan written or multi-device recorded as
not attempted; the primary qualified. P5.2 adds this coverage on top of P5.1b's
calibration path only.

## Sprint 12 — release readiness

Child plan:
[`../product-release/sprint-plan.md`](../product-release/sprint-plan.md).
Brief:
[`../product-release/sprints/01-release-readiness.md`](../product-release/sprints/01-release-readiness.md).
Specs:
[`../product-release/specs/release-readiness/spec.md`](../product-release/specs/release-readiness/spec.md),
[`specs/release-evidence/spec.md`](specs/release-evidence/spec.md).

Entry: P0–P4 results including actual measurements, and measured P5 including
the same-cell P5.2 primary qualification (tasks 10.1–10.7 and 11.1–11.8).
Product inference is GPU-only on open GGUF and D-LI-06 is resolved for the GPU
requirement, so P5 is not conditional: a missing or failed P5 result leaves
P6.1 NOT_RUN with a named blocker, owner and expiry, never a CPU-only release.
CPU is a test-phase oracle only (no CPU product backend, serving or fallback);
RAM/SSD staging is allowed. The independent stock plus same-cell nvdriver
controls (D-REV-4), single-GPU VFIO-only safety and the hardware/driver HOLD
(H1) are unchanged.

- [ ] 12.1 Run the ratified one-model daily-driver cell on the qualified GPU
      product path; record every threshold result. The second graph is not part
      of P6.1.
- [ ] 12.2 Assemble the release-evidence bundle with the tested cell including
      the measured P5 and same-cell P5.2 primary result, evidence classes and raw
      samples; reject any missing field; any miss is FAIL and is never retried
      to pass.
- [ ] 12.3 Prove packaging, version identity, fresh install and prior-version
      upgrade; no weights shipped.
- [ ] 12.4 Prove operator controls: start, status, stop, restart, and the
      fail-closed path.
- [ ] 12.5 Run the sustained and cancellation gates; record failures as FAIL.
- [ ] 12.6 Independent audit of the bundle against the commands that produced
      it.
- [ ] 12.7 Owner records the release decision and the exact claim wording.

Gate: the release gate is PASS only when every ratified threshold returns PASS;
any FAIL or NOT_RUN row keeps the gate FAIL or NOT_RUN, never PASS. The bundle
satisfies every release-evidence field; no private path, host name or secret.

## Sprint 13 — expansion qualification

Child plan:
[`../product-release/sprint-plan.md`](../product-release/sprint-plan.md).
Brief:
[`../product-release/sprints/02-expansion-qualification.md`](../product-release/sprints/02-expansion-qualification.md).
Spec:
[`../product-release/specs/expansion-qualification/spec.md`](../product-release/specs/expansion-qualification/spec.md).

Entry: P6.1 PASS. P6.2a cannot be accepted before P6.1 PASS; P6.2b
preparation may run in parallel but never feeds the P6.1 gate.

- [ ] 13.1 Second graph (P6.2a): one distinct owned graph through the same
      runtime, request, operator and backend contracts in a separate
      release-envelope rerun on the GPU product path compared against the
      independent CPU oracle, with 100% exact deterministic tokens/stops/EOS
      against the independent same-artifact reference and separately scored
      task/tool quality and finite logits. It consumes no credit from the P5.2
      device-path second graph and none crosses back (O-REV-1). This is
      mandatory for any platform claim and is not optional.
- [ ] 13.2 Native container (P6.2b): index, shard and graph parity on its own
      cell.
- [ ] 13.3 Vision (P6.2b): projector embeddings and image-to-token parity
      against the reference, with the projector in its own budget.
- [ ] 13.4 Speculative (P6.2b): verifier-only differential and draft
      invariance; output unchanged when the drafter is added or removed.
- [ ] 13.5 Wider parity backlog (P6.2b): product surfaces, API/control and
      packaging rows gated independently.
- [ ] 13.6 Multi-device (P6.2b): only if P5.2 earned it; separate gate and
      rollback.
- [ ] 13.7 Record each expansion as PASS, FAIL or NOT_RUN without moving the
      core release.

Gate: P6.2a second graph is qualified for any platform claim; each P6.2b
expansion has its own tested cell and its own disposition.
