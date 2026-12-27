# Matched benchmark

<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Measurement cells are declared before execution
<!-- id: product-measurement-01 -->

A benchmark result SHALL be comparable only when its cell key and run manifest were written before the run. The key SHALL name model identity and physical files, tensor-level quant, graph family, context, slot or batch, feature state, backend/device class, page state, build and input hashes, baseline reference, target, minimum sample count, stop rule and quality gate. A result without a matching pre-run manifest SHALL be reported as non-comparable.

#### Scenario: Comparable cell

- **WHEN** a run is proposed for a declared model, quant, graph, context, feature state, backend/device and quality gate
- **THEN** the pre-run manifest carries those fields plus the baseline, target, minimum sample count, stop rule and page state, and the result is reported under the same key

#### Scenario: Missing or drifted manifest

- **WHEN** the manifest is absent, edited after the first sample, or the observed cell differs from the declared key
- **THEN** the result is non-comparable and is excluded from any target or release gate

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-01 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no pre-run manifest writer or cell ledger exists; the definition is review-enforced by the independent benchmark auditor and no review record exists |

### Requirement: Reported performance and quality are distribution-aware and honest
<!-- id: product-measurement-02 -->

A report SHALL keep prefill rate, TTFT and decode rate distinct; SHALL derive decode from actual generated tokens rather than the requested maximum; SHALL record the observed stop reason per cell; and SHALL report percentiles with the sample count and the quality outcome in a separate field. A conflicting `max_completion_tokens`/`max_tokens` pair SHALL be rejected by the server, and the cell SHALL record the single accepted cap.

#### Scenario: Normal report

- **WHEN** a cell has its declared cold/warm runs, at least the declared minimum sample count and a recorded stop reason
- **THEN** it reports prefill and TTFT, actual decode, median and declared percentiles with n, page state, stop reason, and the quality gate outcome

#### Scenario: Underpowered or mixed result

- **WHEN** the sample count is below the declared minimum, page states are merged, the stop reason is missing, or a speed figure lacks its quality outcome
- **THEN** the metric is marked underpowered or ineligible and no target is claimed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-02 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |

### Requirement: A token-cap stop invalidates the quality and decode claims
<!-- id: product-measurement-05 -->

A token-cap stop SHALL invalidate the quality claim, SHALL disqualify the run from being posted as decode throughput, and SHALL report its generated-token figure only under a distinct labelled outcome (`truncated-token-cap`) that is excluded from every decode-throughput percentile, median, target and claim. Acceptance or throughput SHALL NOT be presented as quality.

#### Scenario: A token cap truncates the run

- **WHEN** the observed stop reason is a token cap rather than a natural stop or EOS
- **THEN** the run is disqualified from decode-throughput posting, its generated-token figure is reported only under the distinct `truncated-token-cap` outcome and excluded from every decode percentile, median, target and throughput claim, and the quality claim is invalid

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-05 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |

### Requirement: Cold and warm are defined by a recorded page-cache inspection
<!-- id: product-measurement-06 -->

Cold and warm SHALL be operationally defined against an observable page-cache condition that is checkable from the cell manifest alone. A cell SHALL record the page-cache drop method applied to the model's backing files, the output of a page-cache inspection of those same files taken immediately before the first sample, and the resident-page threshold it declares. The drop method, the inspection output and the threshold SHALL be recorded before the run.

#### Scenario: Page state cannot be documented

- **WHEN** the page-cache drop method for a cold run is not recorded, the pre-sample inspection output or the resident-page threshold is not recorded, the warm run is not a repeated prompt after a first full run, or the inspection output does not match the claimed state
- **THEN** the page state is labelled `unknown` and the cell is excluded from cold/warm claims

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-06 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |

### Requirement: Cold and warm page states are resolved from the inspection
<!-- id: product-measurement-07 -->

Cold SHALL mean that pre-sample inspection reports the model's backing files evicted at or below the declared threshold. Warm SHALL mean the same prompt is repeated on the same cell with no intervening drop, and the inspection taken before the repeat reports the backing files resident above that threshold.

#### Scenario: Cold and warm are resolved from the recorded inspection

- **WHEN** a manifest records the drop method, the pre-sample inspection output and the resident-page threshold for a cold cell and for its warm repeat
- **THEN** the cold run is accepted only if the inspection shows the backing files evicted at or below the threshold, and the warm run only if the repeat's inspection shows them resident above it; otherwise the page state is `unknown`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-07 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |

### Requirement: An undocumentable page state is unknown and excluded
<!-- id: product-measurement-08 -->

If any of them is missing, or the inspection output does not match the claimed state, the page state SHALL be labelled `unknown` and the cell SHALL be excluded from cold/warm claims.

#### Scenario: Page state cannot be documented

- **WHEN** the page-cache drop method for a cold run is not recorded, the pre-sample inspection output or the resident-page threshold is not recorded, the warm run is not a repeated prompt after a first full run, or the inspection output does not match the claimed state
- **THEN** the page state is labelled `unknown` and the cell is excluded from cold/warm claims

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-08 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |

### Requirement: The sample-count floor is declared before the run
<!-- id: product-measurement-09 -->

The minimum sample count SHALL be declared in the ledger before the run. A single sample SHALL be a smoke result and SHALL NOT be performance evidence; the numeric floor per cell class is BLOCKED: architect input (see evidence-governance-addenda).

#### Scenario: A single sample is offered as performance evidence

- **WHEN** a cell reports one sample, or the minimum sample count was not declared before the run
- **THEN** the result is labelled smoke, no percentile band or target is claimed, and it is excluded from performance evidence

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-09 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |

### Requirement: A baseline reference is a reproduced same-cell measurement
<!-- id: product-measurement-10 -->

A baseline reference SHALL be a reproduced same-cell measurement. A reproduced upstream figure SHALL be labelled `reproduced upstream` and SHALL NOT be mixed with an in-house baseline without that label.

#### Scenario: The baseline is an upstream reproduction

- **WHEN** the baseline reference comes from a reproduced upstream implementation rather than an in-house cell
- **THEN** it is labelled `reproduced upstream` and is not reported as an in-house baseline

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-10 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no percentile/stop-reason recorder or page-cache inspection surface exists; review-enforced, no review record; the numeric sample floor stays BLOCKED: architect input |
