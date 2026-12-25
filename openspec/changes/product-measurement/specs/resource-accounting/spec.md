# Resource accounting

## ADDED Requirements

### Requirement: Tier budgets close before allocation

For every planned run the engine SHALL compute, per GPU, RAM and SSD tier, usable budget and demand for weights, graph state, scratch, read-ahead window and outputs at each declared long-context step, and SHALL refuse allocation before committing bytes when any term is unknown or the demand exceeds the budget, naming the tier, step and limiting term. No silent spill, precision change, context cut or partial model is permitted.

#### Scenario: Budget closes

- **WHEN** every declared step's demand fits its tier budgets and all terms are known
- **THEN** the plan is accepted with per-tier occupancy and the limiting term recorded

#### Scenario: Overcommit or unknown term

- **WHEN** a step exceeds a tier budget, or a required term cannot be measured
- **THEN** allocation is refused before any bytes are committed, with tier, step and limiting term named

### Requirement: Accounting separates physical occupancy from logical demand

Counters SHALL report per-tier physical bytes, logical referenced bytes, bytes read, hit/miss or page-fault counts, and peak and steady occupancy with the observation point. The backing-file inventory SHALL deduplicate hardlink aliases by device/inode. Runtime occupancy SHALL count each distinct live allocation, replica, staging buffer and resident cache page in its physical memory pool, counting shared pages once only where sharing is proven. A shared CPU/GPU pool SHALL satisfy one combined peak budget including concurrent requests. A virtual mapping is not a resident allocation. An ambiguous value SHALL be flagged and SHALL NOT be reported as headroom.

#### Scenario: Normal snapshot

- **WHEN** a prepared model and request state are measured
- **THEN** the snapshot gives physical and logical bytes per tier, IO since start, bank/page behavior and peak/steady occupancy with the observation point

#### Scenario: Same inode, several paths

- **WHEN** two paths reference one hardlinked file but two independent device buffers hold the same rows
- **THEN** the inventory counts one file, the device budget includes both buffers, and the trace counts accesses rather than aliases

#### Scenario: Shared memory overcommit

- **WHEN** CPU and GPU demands fit separately but their simultaneous allocations exceed one shared pool, or page sharing cannot be proven and the conservative total exceeds capacity
- **THEN** admission fails before allocation, even if summing nominal tier capacities would appear to fit
