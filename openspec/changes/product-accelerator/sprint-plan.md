# Sprint plan — product-accelerator

**State:** proposed P5 child of [local-inference-2026](../local-inference-2026/proposal.md); no sub-sprint started. **Queue:** [tasks.md](tasks.md). **Briefs:** [P5.1](sprints/01-device-qualification.md), [P5.2](sprints/02-accelerated-inference.md).
## Route

| Sub-sprint | Goal | Depends on | Exit gate | Brief |
| --- | --- | --- | --- | --- |
| P5.1a | Qualification cell on an approved stock host | P0, D-LI-05 | cell note: approval, identity, revision, commands; stock fixture PASS; same-cell nvdriver PASS | [01](sprints/01-device-qualification.md) |
| P5.1b | Real-model stock-device qualification | P5.1a current PASS; P1.1; P1.2 CPU reference; P3.2a; P4.1 + calibration backend | calibration parity plus measured fit; same-cell nvdriver PASS | [01](sprints/01-device-qualification.md) |
| P5.2a | Explicitly selected backend, per-backend coverage and calibration, parity, transfer | P5.1b PASS; P4; P1.2 | explicit GPU selection with no CPU product fallback; backend coverage and calibration per cell with no cross-credit; off-device no-fallback, parity including the same-cell primary (mandatory before P6.1), transfer | [02](sprints/02-accelerated-inference.md) |
| P5.2b | Split plan and rollback | P5.2a; P4.2 | plan and rollback recorded; split NOT_RUN | [02](sprints/02-accelerated-inference.md) |

## Order

- Only the P5.1a stock fixture is independent after P0 and D-LI-05 (approved host, window, safety); a missing or nonpassing fixture always stops and no model step follows.
- P5.1b has no NOT_RUN shortcut: it requires a current same-cell P5.1a PASS, P1.1 verified artifact identity, a P1.2 CPU reference for that calibration graph, P3.2a admission, and a minimal packed device operator path (P4.1 plus the calibration backend brought up in P5.1b, not depending on P5.2). The second graph is not part of calibration; its device-path qualification is P5.2 (task 3.5), while product-release P6.2a is a separate release-envelope rerun on the GPU product path against the independent CPU oracle. Neither cross-credits (O-REV-1).
- P5.2 adds general backend coverage, transfer, split plan and the primary model and needs P5.1b PASS, P4 and P1.2. P4.2 needs the P3.2 resource contract; P3.1 measurements repeat on each qualified path when available.
- P6.1 requires measured P5 including the same-cell P5.2 primary qualification (task 3.4/11.8). Product inference is GPU-only on open GGUF and D-LI-06 is resolved for the GPU requirement, so an unmeasured or failed P5 leaves P6.1 NOT_RUN; there is no CPU-only release, no CPU product backend, serving path or fallback, and the CPU stays a test-phase oracle only while RAM/SSD staging is allowed.
- The alternate driver H1 remains a separate track with no driver implementation in this package; a current same-cell H1 PASS is a hard requirement of every P5 qualification, in addition to the stock P5.1a/b controls which it never replaces (D-REV-4), and Execution proceeds as self-authorized work: the AI sets up its own safeguards and executes on the named cell. GAP-DRV links are references only, not dependencies.

**Current priority note (2026-12-25).** The [GPU plan](../../../docs/GPU-PLAN.md)
names Rust `nvdriver` as the current lead GPU engineering target. This priority
is decided, but execution is not approved: the stock P5.1a/b controls stay
mandatory and are never replaced. The alternate driver requires its own separate
qualification contract and cell; that contract is self-authorized, and this
note confers no approval. An alternate result is not evidence for a stock P5 row.
P5.1a stays independent after P0 and D-LI-05; a Pascal research baseline (GPU plan G2, the research-control cell) and the 16 GiB Ada product-qualification cell are two separate gates, and neither discharges or cross-credits the other (D-REV-3). Before any driver A/B, on each physical GPU: that alternate contract is
approved, the same-cell stock fixture PASSes, the same-cell alternate fixture
PASSes, and the real Qwen3.8 2B Q6_K calibration path matches its CPU reference
on both arms. A Pascal result is not transferable to the 16 GiB Ada target.

Every nvdriver task, including review, starts with
`python3 -B scripts/check-nvdriver.py` (fast-forward, then validate; quote its
PASS line). Verify a prior claim with `--expect <prior-claim-sha>` before using
it, and run `--expect <run-start-sha>` before every qualification, evidence write
and handoff. Drift invalidates current claims: refresh and repeat the affected
review or qualification; exact-SHA historical citations only. There is no fixed
pin or once-only review exception. D-4/D-5/D-LI-05/07 and the self-authorized for official
gates are unchanged. Section 13 of the owner decisions supersedes the guest
requirement: approved device work is single-GPU bare metal with integrated
display and the GPU plan's safety and recovery authority. No guest or container. G4 and other CPU, documentation
or offline work never wait on hardware. Upstream publication always requires
explicit user approval.

## SL-0025 / PT-0026 — served dense prefill

Follow [the prefill work sequence](sprints/02-accelerated-inference.md#served-dense-prefill-pt-0026).
This is not the split-plan partition. Offline work may proceed independently;
model and device measurements remain self-authorized. The executor for any future
approved run is governed by product-evidence/decisions.md section 13.

## Roles and gates

The writer executes one sub-sprint and writes the evidence; a separate independent reviewer re-reads artifacts and gates; only the lead commits. Tasks and evidence land in one diff; a red gate is a result, never retried into green; a rollback preserves the failure record and never rewrites a failure as NOT_RUN. A gate result is only PASS, FAIL or NOT_RUN; BLOCKED is workflow status and maps to NOT_RUN with a named blocker, owner and expiry (never invented). Negative paths are proven off-device, never on a device. Open decisions use the single parent namespace (owner ruling, review addenda 2026-12-25, O-REV note): approved host and window is D-LI-05, primary pairing and second graph is D-LI-02, whether multi-device is in the first P6 envelope is D-LI-08, and D-LI-06 is resolved for the GPU requirement only (every release claim includes the GPU envelope and requires measured P5 including the same-cell P5.2 primary; no CPU product path). The former D-ACC-1/2/3 labels are retired and no second decision registry is maintained.
