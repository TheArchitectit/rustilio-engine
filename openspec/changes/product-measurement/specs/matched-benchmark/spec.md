# Matched benchmark

## ADDED Requirements

### Requirement: Measurement cells are declared before execution

A benchmark result SHALL be comparable only when its cell key and run manifest were written before the run. The key SHALL name model identity and physical files, tensor-level quant, graph family, context, slot or batch, feature state, backend/device, page state, build and input hashes, baseline reference, target, sample plan, stop rule and quality gate. A result without a matching pre-run manifest SHALL be reported as non-comparable.

#### Scenario: Comparable cell

- **WHEN** a run is proposed for a declared model, quant, graph, context, feature state, backend/device, page state and quality gate
- **THEN** the pre-run manifest carries those fields plus the baseline, target, sample plan and stop rule, and the result is reported under the same key

#### Scenario: Missing or drifted manifest

- **WHEN** the manifest is absent, edited after the first sample, or the observed cell differs from the declared key
- **THEN** the result is non-comparable and is excluded from any target or release gate

### Requirement: Reported performance and quality are distribution-aware and honest

A report SHALL keep prefill rate, TTFT and decode rate distinct; SHALL derive decode from actual generated tokens rather than the requested maximum; SHALL keep cold and warm page states as separate cells; and SHALL report percentiles with the sample count and the quality outcome in a separate field. Acceptance or throughput SHALL NOT be presented as quality.

#### Scenario: Normal report

- **WHEN** a cell has its declared cold/warm runs and at least the minimum sample count
- **THEN** it reports prefill and TTFT, actual decode, median and declared percentiles with n, page state, and the quality gate outcome

#### Scenario: Underpowered or mixed result

- **WHEN** the sample count is below the declared minimum, page states are merged, or a speed figure lacks its quality outcome
- **THEN** the metric is marked underpowered or ineligible and no target is claimed
