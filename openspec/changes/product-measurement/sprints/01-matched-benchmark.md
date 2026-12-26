# Sprint P3.1 — matched benchmark

**Entry/dependencies:** P0 accepted. P3.1a needs no path or model run; P3.1b needs accepted P3.1a and P3.2a, P1.2 graph state and an available qualified path.
**Owner role:** benchmark writer (role, not an assignment). **Reviewer role:** independent benchmark auditor, a separate session, never the writer.
**Effort:** P3.1a 2 days; P3.1b 1–2 days per path.
**Pass:** P3.1a's review maps every cell field to an observation; P3.1b recomputes each percentile from raw samples, and every available cell is recorded or explicitly NOT_RUN.
**Stop:** a cell cannot name model/quant/feature/page state or quality gate, or a baseline or target is chosen after results; stop and return to P3.1a.
**Rollback:** remove these planning artifacts; no product or allocation state exists.
**Evidence:** manifest template, cell matrix, per-cell raw record and an audit note.

## P3.1a — declare baseline and cells
Deliverables: P0 baseline pin; cell-key schema; manifest template; metric definitions; minimum samples and percentiles with the numeric floor recorded as an open `NOT_RUN` with owner `rustilio maintainers`, expiry `2027-01-25` (D-4 settlement); operational cold/warm rule resolved from a pre-sample page-cache inspection of the model's backing files, with the drop method, inspection output and resident-page threshold recorded in the manifest; per-model quality gate; observed stop-reason field with a token-cap stop disqualified from decode-throughput posting; reproduced same-cell baseline rule with the `reproduced upstream` label; non-comparable rule.
Tests: review every field as observable; reject a manifest missing a gate, baseline, sample count or stop rule; confirm no target is set after data; confirm a single sample is labelled smoke; confirm cold/warm resolves only from the recorded inspection output and threshold; confirm a token-cap stop is disqualified from decode-throughput posting.

## P3.1b — record comparable cells
Deliverables: one record per available path and cell (Qwen4 primary, second graph, small hybrid or calibration), a separate beyond-memory or partial 2/5 reject, raw samples and a NOT_RUN list.
Tests: recompute each percentile from raw; reject a drifted manifest; verify quality stays separate from speed and draft acceptance; disqualify a token-cap stop from decode-throughput posting (distinct `truncated-token-cap` outcome) and invalidate its quality claim; label an upstream baseline `reproduced upstream`; resolve cold/warm from the recorded pre-sample inspection.
