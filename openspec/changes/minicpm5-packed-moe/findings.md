# MiniCPM5 delivery scope — 2027-01-01

Blocking note under the handoff rule. [Inspected] `git show` at `12e50b82cdad87f06dd9eb9f0a934ca54c0982d0`; `git show refs/claims/ledger:partitions/<id>.jsonl` at `82d3aeda7c213734ce6cc6842775240cfdfc14dc`. This plan does not re-open accepted work or authorize a run. The working limit is two concurrent agents, one writer per checkout and branch. Use the existing gates once per tested revision, not one dispatch per agent.

## Delivery order

| Priority | Owner and boundary | Exit evidence |
| --- | --- | --- |
| P0 | PT-0050, tasks 4.1–4.3 (TK-0198–0200): backend refusal and truthful served GPU reporting | One prepared graph, explicit cell, two cache rows with request attribution, operator and placement disclosure, and independent layer comparison on the same revision. Refuse an incompatible prepared backend before readiness. |
| P0 | Graph owner: scope a follow-up to accepted PT-0024, tasks 2.3–2.4 | Match the full independent graph on greedy IDs, EOS, stop and finite teacher-forced logits; demonstrate the loopback response and record actual allocation and usable context. A layer test is not this proof. |
| P1 | MiniCPM5 operator owner: separate proposed partition for packed serving | Change routed expert projections only. Retain decoded comparison, publish the chosen arithmetic and refuse missing kernels. Measure quality against an independent reference before promoting it. |
| P2 | Residency owner: separate proposed partition for retained weights, then SSD budgeting | Establish scratch and weight budgets before allocation. Account for device, RAM and SSD bytes separately. Test forced eviction and promotion, object identity and the D-LI-12 free-space rule. No disk speed claim from logical counters. |
| P3 | Performance owner: follow-up to accepted PT-0043, P5.2e | Record same-cell baseline before P1, repeat after each isolated change. Track first token, prefill, decode, transfers, peak allocation and tier traffic for the same inputs. Keep only measured gains with correctness intact. |
| P4 | Qualification owners: PT-0016, P6.1, then PT-0020 | Apply the independent same-cell controls and separate expansion rerun. A diagnostic, a feature branch and an alpha tag confer no release qualification. |

## Open gaps

- **SCOPE-01 — lead.** PT-0024 was accepted but the capability closure says NOT_RUN. Record the missing proof under a new partition rather than attaching later results to a historical SHA. PT-0020 owns the P6.2a release envelope, not new operator development. No additional model, DSpark drafting, alternate driver or container work in this sprint.
- **SCOPE-02 — planning owner.** The tracker snapshot ends at SL-0047; the registry includes SL-0048 and SL-0049. Use the live ledger. Regenerate and audit the snapshot separately. Keep slice alias P6.6 qualified by ID; two slices share it. Never change task IDs to resolve an alias.
- **SCOPE-03 — evidence owner.** `scripts/slice_partitions.py` checks target names or battery text with ancestor references, not actual success. Require an executed result for the tested revision before acceptance. A runner name, a skipped row, a failed battery or an arbitrary ancestor is insufficient. Keep a separate post-run receipt so it need not contain its own commit SHA.
- **SCOPE-04 — safety owner.** Reconcile the model-workload classification with `device-parity-window-2026-12-26` before relying on any run. Do not substitute a lower memory floor, a masked multi-GPU host or a guest for an approved hardware envelope.

The partition map is intentionally narrower than all OpenSpec packages: 84 of 296 qualified requirement IDs are mapped. Classify remaining IDs before proposing work; do not turn research, historical or policy entries into automatic implementation scope. New implementation requires a reviewed partition and claim. No task completion is recorded here.
