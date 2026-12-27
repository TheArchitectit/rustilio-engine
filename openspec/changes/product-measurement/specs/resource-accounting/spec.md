# Resource accounting

<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

## ADDED Requirements

### Requirement: Tier budgets close before allocation
<!-- id: product-measurement-03 -->

For every planned run the engine SHALL compute, per GPU, RAM and SSD tier, usable budget and demand for weights, graph state, scratch, read-ahead window and outputs at each declared long-context step, and SHALL refuse allocation before committing bytes when any term is unknown or the demand exceeds the budget, naming the tier, step and limiting term.

#### Scenario: Budget closes

- **WHEN** every declared step's physical resident demand fits its tier budgets and all terms are known
- **THEN** the plan is accepted with per-tier occupancy and the limiting term recorded

The weights term SHALL be each pool's physical resident weight bytes, counting the resident portion of every backing-file copy and replica in that pool, not the apparent or on-disk size.

#### Scenario: Overcommit or unknown term

- **WHEN** a step exceeds a tier budget, or a required term cannot be measured
- **THEN** allocation is refused before any bytes are committed, with tier, step and limiting term named

No silent spill, precision change, context cut or partial model is permitted.

#### Scenario: Docs-only exercise

- **WHEN** P3.2a works a fit or overcommit case on paper without hardware
- **THEN** every input is a labelled nameplate-plus-margin figure with its margin stated, and no observed capacity is claimed
- **AND** For a real measurement cell, usable capacity SHALL be observed, not nameplate.

A docs-only exercise SHALL use labelled nameplate-plus-margin inputs, state the margin, and SHALL NOT claim observed capacity.

#### Scenario: Logical bytes offered as demand

- **WHEN** logical referenced bytes are compared against a physical tier budget, or the weights term uses apparent size
- **THEN** the closure is invalid and is recomputed from peak physical resident bytes per pool

Demand SHALL be the peak physical resident bytes per pool at each declared step; logical referenced bytes SHALL be recorded separately and SHALL NOT stand in for demand.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-03 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no budget/demand closure implementation exists; the worked fit and overcommit cases (task 2.7) are not recorded; review-enforced |

### Requirement: Accounting separates physical occupancy from logical demand
<!-- id: product-measurement-04 -->

Counters SHALL report per-tier physical bytes, logical referenced bytes, bytes read, hit/miss or page-fault counts, and peak and steady occupancy with the observation point. The backing-file inventory SHALL deduplicate hardlink aliases by device/inode. Runtime occupancy SHALL count each distinct live allocation, replica, staging buffer and resident cache page in its physical memory pool, counting shared pages once only where sharing is proven.

#### Scenario: Normal snapshot

- **WHEN** a prepared model and request state are measured
- **THEN** the snapshot gives physical and logical bytes per tier, IO since start, bank/page behavior and peak/steady occupancy with the observation point

Logical referenced bytes SHALL be reported beside the physical figure and SHALL NOT be offered as capacity or demand.

An ambiguous value SHALL be flagged and SHALL NOT be reported as headroom.

#### Scenario: Same inode, several paths

- **WHEN** two paths reference one hardlinked file but two independent device buffers hold the same rows
- **THEN** the inventory counts one file, the device budget includes both buffers, and the trace counts accesses rather than aliases

#### Scenario: Shared memory overcommit

- **WHEN** CPU and GPU demands fit separately but their simultaneous allocations exceed one shared pool, or page sharing cannot be proven and the conservative total exceeds capacity
- **THEN** admission fails before allocation, even if summing nominal tier capacities would appear to fit
- **AND** A shared CPU/GPU pool SHALL satisfy one combined peak budget including concurrent requests.

A virtual mapping is not a resident allocation.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-04 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no occupancy counter or hardlink dedupe implementation exists; review-enforced; counter ownership is later path work |
