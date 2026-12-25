# Traceability — product accelerator

Proposed package; no task has run and every evidence cell is `planned` or `NOT_RUN`. Names are the exact `### Requirement:` headings; no `<!-- id: -->` or `// spec:` markers are added, so this heading-only delta adds no unhandled ID or invented marker. The same-cell alternate-driver requirement implements p5-nv-01, p5-nv-02 and p5-nv-05 of [evidence-governance-addenda](../evidence-governance-addenda/specs/p5-nvdriver-gate/spec.md); GAP-DRV links are references only, not dependencies. Gaps: [register](../../../docs/review-2026/gaps.md), [alternate-driver change](../alternate-driver-support/traceability.md).

| Requirement (exact) | Sub-sprint | Tasks | Evidence or test (planned) | Open gap |
| --- | --- | --- | --- | --- |
| Device qualification follows recorded safety approval on a stock driver | P5.1a | 1.1, 1.4 | approval record; single-GPU VFIO-only envelope; stock fixture gate | GAP-DRV-05; GAP-011 |
| Every qualification cell records device and environment identity | P5.1a, P5.1b | 1.2, 1.3, 2.6 | identity table; measured fit and context | GAP-DRV-01; GAP-005 |
| The alternate kernel driver requires its own approval and cell | P5.1a, P5.1b | 1.1, 2.3, 4.3 | separate approval record; no stock substitution | GAP-DRV-04; H1 blocked |
| Every P5 qualification requires a same-cell alternate-driver pass alongside stock controls | P5.1a, P5.1b | 1.4, 2.5 | same-cell alternate and stock fixture PASS; no cross-credit | GAP-DRV-04; D-REV-4; p5-nv-01, p5-nv-02, p5-nv-05 |
| Backends are explicitly selected and each is qualified on its own cell | P5.2a | 3.1–3.3 | CPU-only rejection; injected-seam failure | GAP-011; GAP-DRV-07, -09 |
| Real-model device parity precedes any acceleration claim | P5.1b, P5.2a | 2.4, 2.5, 3.4, 3.5 | same-artifact CPU oracle vs device tokens, stops, EOS and logits | GAP-003; GAP-011; GAP-DOC-03 |
| Accelerator data transfer is measured for each cell | P5.2a | 3.6 | transfer table: bytes, counts, bandwidth, variance | GAP-006; GAP-005 |
| Multi-device split requires an explicit plan and rollback | P5.2b | 4.1, 4.2 | plan and rollback; split NOT_RUN | GAP-009; INF-07 |
| Gate dispositions and model-status notes use separate vocabularies | P5.1b, P5.2b | 2.6, 4.2 | tri-state gate rows; BEHAVIOR-PENDING notes only | O-REV-4; p5-nv-03 |
Consumed cross-package evidence: P1.1 artifact identity, P1.2 CPU parity, P3.1/P3.2 measurement and resource contract, P4.1 packed operators, P4.2 residency. A row closes only when a named cell note or test exists at the handed-off revision and an independent reviewer re-read it; a green fixture or header metadata does not close a model row, and the calibration row additionally needs a current same-cell P5.1a PASS, P1.1 identity, a P1.2 CPU reference for that graph, P3.2a admission and the P4.1 calibration backend. A gate result is PASS, FAIL or NOT_RUN; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry.
