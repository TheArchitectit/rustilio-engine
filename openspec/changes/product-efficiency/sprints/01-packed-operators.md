# Sprint P4.1 — packed operators

**Entry / dependencies:** P0 gate integrity, P1.1 artifact lifecycle, P3.1a benchmark design and P3.2a resource contract accepted for the cell. P4.1 runs in parallel with P1.2; both need P1.1 and the P3.2a contract, and P4.1 also needs P3.1a. Pinned pack identity only; no download, model read, device or driver action; LLMs OFF. This is a proposed sprint, not an authorization.
**Owner role (to be assigned):** engine writer. **Reviewer role (to be assigned):** independent engine auditor in a separate session; not the writer.
**Effort:** M, split across P4.1a (S) and P4.1b (M).
**Observable pass:** every requirement in [the spec](../specs/packed-operators/spec.md) has a named test; all descriptor negatives reject before read; each supported quant family matches the CPU oracle; over-budget scratch fails before allocation.
**Stop:** inspected bytes contradict the header beyond the declared tolerance, or a required family has no independent oracle. Record the boundary; do not widen tolerance or label the model supported.
**Rollback:** disable that tensor family behind the new contract and keep the prior qualified GPU path inert; the CPU remains the test-phase oracle only, never a product backend or fallback; destroy no pack or shared state. A failed capability is disabled per family, not tolerated.
**Evidence:** test names and command output at the reviewed head, plus traceability rows updated; P3 owns any performance measurement.

## P4.1a — Checked descriptors and layout

Deliverables: descriptor schema; ingest checks over the pinned index; negative cases for truncation, overlap, misalignment and label mismatch; second-reader cross-check; stable identity across two loads.
Tests: accept the complete set; reject each negative before read; prove request state cannot mutate descriptors.

## P4.1b — Quant kernels and bounded scratch

Deliverables: capability table per family and block layout; per-tensor dispatch for heterogeneous quants; oracle comparison on pinned ranges; declared scratch bound per operator and shape.
Tests: mixed-quant values unchanged; unsupported family returns a capability error; over-budget scratch fails before allocation; repeated calls show no hidden growth.
