# Matched benchmark

## ADDED Requirements

### Requirement: Measurement cells are declared before execution

A benchmark result SHALL be comparable only when its cell key and run manifest were written before the run. The key SHALL name model identity and physical files, tensor-level quant, graph family, context, slot or batch, feature state, backend/device class, page state, build and input hashes, baseline reference, target, minimum sample count, stop rule and quality gate. A result without a matching pre-run manifest SHALL be reported as non-comparable.

#### Scenario: Comparable cell

- **WHEN** a run is proposed for a declared model, quant, graph, context, feature state, backend/device and quality gate
- **THEN** the pre-run manifest carries those fields plus the baseline, target, minimum sample count, stop rule and page state, and the result is reported under the same key

#### Scenario: Missing or drifted manifest

- **WHEN** the manifest is absent, edited after the first sample, or the observed cell differs from the declared key
- **THEN** the result is non-comparable and is excluded from any target or release gate

### Requirement: Reported performance and quality are distribution-aware and honest

A report SHALL keep prefill rate, TTFT and decode rate distinct; SHALL derive decode from actual generated tokens rather than the requested maximum; SHALL record the observed stop reason per cell; and SHALL report percentiles with the sample count and the quality outcome in a separate field. A token-cap stop SHALL invalidate the quality claim and SHALL label the decode figure truncated. Acceptance or throughput SHALL NOT be presented as quality.

Cold and warm SHALL be operationally defined: cold is a page state produced by a documented page-cache drop method recorded in the cell, and warm is a repeated prompt after a first full run. If the drop method cannot be recorded, the page state SHALL be labelled `unknown` and excluded from cold/warm claims.

The minimum sample count SHALL be declared in the ledger before the run. A single sample SHALL be a smoke result and SHALL NOT be performance evidence; the numeric floor per cell class is BLOCKED: architect input (see evidence-governance-addenda).

A baseline reference SHALL be a reproduced same-cell measurement. A reproduced upstream figure SHALL be labelled `reproduced upstream` and SHALL NOT be mixed with an in-house baseline without that label. A conflicting `max_completion_tokens`/`max_tokens` pair SHALL be rejected by the server, and the cell SHALL record the single accepted cap.

#### Scenario: Normal report

- **WHEN** a cell has its declared cold/warm runs, at least the declared minimum sample count and a recorded stop reason
- **THEN** it reports prefill and TTFT, actual decode, median and declared percentiles with n, page state, stop reason, and the quality gate outcome

#### Scenario: Underpowered or mixed result

- **WHEN** the sample count is below the declared minimum, page states are merged, the stop reason is missing, or a speed figure lacks its quality outcome
- **THEN** the metric is marked underpowered or ineligible and no target is claimed

#### Scenario: A single sample is offered as performance evidence

- **WHEN** a cell reports one sample, or the minimum sample count was not declared before the run
- **THEN** the result is labelled smoke, no percentile band or target is claimed, and it is excluded from performance evidence

#### Scenario: Page state cannot be documented

- **WHEN** the page-cache drop method for a cold run is not recorded, or the warm run is not a repeated prompt after a first full run
- **THEN** the page state is labelled `unknown` and the cell is excluded from cold/warm claims

#### Scenario: A token cap truncates the run

- **WHEN** the observed stop reason is a token cap rather than a natural stop or EOS
- **THEN** the decode figure is labelled truncated and the quality claim is invalid

#### Scenario: The baseline is an upstream reproduction

- **WHEN** the baseline reference comes from a reproduced upstream implementation rather than an in-house cell
- **THEN** it is labelled `reproduced upstream` and is not reported as an in-house baseline
