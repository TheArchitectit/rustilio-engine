# P3.1a contracts - index

Documentation-only declarations for SL-0009 (P3.1a). These files were written
**before** any measurement cell exists. They record no result; `NOT_RUN` is a
disposition, never an evidence class. P3.1a needs no path or model run.

| File | Deliverable it carries |
| --- | --- |
| [`measurement-contract.md`](measurement-contract.md) | P0 baseline pin; metric definitions; minimum samples and percentiles (`BLOCKED: architect input`); cold/warm inspection rule; stop-reason rule; per-model quality gate; reproduced same-cell / `reproduced upstream` baseline rule; non-comparable rule; evidence vocabulary; Stop conditions |
| [`cell-key-schema.md`](cell-key-schema.md) | Cell-key schema and the field-to-observation (observability) map |
| [`manifest-template.md`](manifest-template.md) | Fillable pre-run run-manifest template with the page-cache block and reject checklist |
| [`cell-matrix.md`](cell-matrix.md) | Declared cell matrix and the H-DD routing |

**Consumed:** the accepted P0.1a pin and the P0.1b workload contracts, portfolio
manifest and D-LI-01..03 ratifications. **Not consumed:** a graph state, an
independent reference for most rows, a matched owned Qwen4 baseline or a device
window - each stays `NOT_RUN` with its named blocker.

**Review entry.** A reviewer maps every cell field to an observation
(`cell-key-schema.md` Sec. 2) and applies the reject checklist
(`manifest-template.md` Sec. 5). The five acceptance rows of SL-0009 are checked
there: every field observable; no target after data; a single sample labelled
`smoke`; cold/warm only from the recorded inspection and threshold; a token-cap
stop disqualified from decode posting.
