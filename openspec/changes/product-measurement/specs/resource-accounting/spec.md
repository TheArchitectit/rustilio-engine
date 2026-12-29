# Resource accounting

<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Tier budgets close before allocation
<!-- id: product-measurement-03 -->

For every planned run the engine SHALL compute, per GPU, RAM and SSD tier, usable budget and demand for weights, graph state, scratch, read-ahead window and outputs at each declared long-context step, and SHALL refuse allocation before committing bytes when any term is unknown or the demand exceeds the budget, naming the tier, step and limiting term. No silent spill, precision change, context cut or partial model is permitted.

#### Scenario: Budget closes

- **WHEN** every declared step's physical resident demand fits its tier budgets and all terms are known
- **THEN** the plan is accepted with per-tier occupancy and the limiting term recorded

#### Scenario: Overcommit or unknown term

- **WHEN** a step exceeds a tier budget, or a required term cannot be measured
- **THEN** allocation is refused before any bytes are committed, with tier, step and limiting term named

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-03 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no budget/demand closure implementation exists; the worked fit and overcommit cases (task 2.7) are recorded in `evidence/p32a/worked-cases.md` (2026-12-27); review-enforced |

### Requirement: Demand and the weights term are physical resident bytes
<!-- id: product-measurement-11 -->

Demand SHALL be the peak physical resident bytes per pool at each declared step; logical referenced bytes SHALL be recorded separately and SHALL NOT stand in for demand. The weights term SHALL be each pool's physical resident weight bytes, counting the resident portion of every backing-file copy and replica in that pool, not the apparent or on-disk size.

#### Scenario: Logical bytes offered as demand

- **WHEN** logical referenced bytes are compared against a physical tier budget, or the weights term uses apparent size
- **THEN** the closure is invalid and is recomputed from peak physical resident bytes per pool

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-11 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no budget/demand closure implementation exists; the worked fit and overcommit cases (task 2.7) are recorded in `evidence/p32a/worked-cases.md` (2026-12-27); review-enforced |

### Requirement: Usable capacity is observed, not nameplate
<!-- id: product-measurement-12 -->

For a real measurement cell, usable capacity SHALL be observed, not nameplate. A docs-only exercise SHALL use labelled nameplate-plus-margin inputs, state the margin, and SHALL NOT claim observed capacity.

#### Scenario: Docs-only exercise

- **WHEN** P3.2a works a fit or overcommit case on paper without hardware
- **THEN** every input is a labelled nameplate-plus-margin figure with its margin stated, and no observed capacity is claimed

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-12 | RECORD | `openspec/changes/product-measurement/design.md` | NOT_RUN - docs-only contract: no budget/demand closure implementation exists; the worked fit and overcommit cases (task 2.7) are recorded in `evidence/p32a/worked-cases.md` (2026-12-27); review-enforced |

### Requirement: Accounting separates physical occupancy from logical demand
<!-- id: product-measurement-04 -->

Counters SHALL report per-tier physical bytes, logical referenced bytes, bytes read, hit/miss or page-fault counts, and peak and steady occupancy with the observation point. The backing-file inventory SHALL deduplicate hardlink aliases by device/inode. Logical referenced bytes SHALL be reported beside the physical figure and SHALL NOT be offered as capacity or demand. An ambiguous value SHALL be flagged and SHALL NOT be reported as headroom.

#### Scenario: Normal snapshot

- **WHEN** a prepared model and request state are measured
- **THEN** the snapshot gives physical and logical bytes per tier, IO since start, bank/page behavior and peak/steady occupancy with the observation point

#### Scenario: Same inode, several paths

- **WHEN** two paths reference one hardlinked file but two independent device buffers hold the same rows
- **THEN** the inventory counts one file, the device budget includes both buffers, and the trace counts accesses rather than aliases

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-04 | PARTIAL | `src/graph_state/occupancy.rs` | `tests/resource_occupancy.rs` (`cargo test --locked --test resource_occupancy`, 6/6 PASS); `openspec/changes/product-measurement/evidence/p32b-counters.md` records counter schema, P1.1/P4 mapping, synthetic CPU/hardlink proofs, and explicit `NOT_RUN` entries for live real-model/Class R cells pending `D-LI-05` |

### Requirement: Occupancy counts every live allocation in its physical pool
<!-- id: product-measurement-13 -->

Runtime occupancy SHALL count each distinct live allocation, replica, staging buffer and resident cache page in its physical memory pool, counting shared pages once only where sharing is proven. A shared CPU/GPU pool SHALL satisfy one combined peak budget including concurrent requests. A virtual mapping is not a resident allocation.

#### Scenario: Shared memory overcommit

- **WHEN** CPU and GPU demands fit separately but their simultaneous allocations exceed one shared pool, or page sharing cannot be proven and the conservative total exceeds capacity
- **THEN** admission fails before allocation, even if summing nominal tier capacities would appear to fit

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-measurement-13 | PARTIAL | `src/graph_state/occupancy.rs` | `tests/resource_occupancy.rs` (`cargo test --locked --test resource_occupancy`, 6/6 PASS); proves live-allocation/replica/staging/cache accounting, proven vs unproven page sharing, virtual-mapping exclusion, and shared CPU/GPU pool overcommit rejection before allocation; live Class R cells remain `NOT_RUN` pending `D-LI-05` |
