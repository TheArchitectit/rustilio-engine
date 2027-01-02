
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Two qualification cells are defined
<!-- id: gpu-cell-01 -->

The hardware programme SHALL use two cells with separate gates: a Pascal GP102 research-control cell (G2) and a 16 GiB Ada product-qualification cell. Each gate SHALL run in exactly one cell.

#### Scenario: Cell is named

- **WHEN** a hardware result is recorded
- **THEN** it names the cell it ran in

#### Scenario: No cell is named

- **WHEN** a hardware claim does not name its cell
- **THEN** it is recorded `NOT_RUN`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gpu-cell-01 | RECORD | `docs/GPU-PLAN.md`, `openspec/changes/product-accelerator/sprint-plan.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: the plan defines the two qualification cells, names this requirement id and the gap-manifest entry binds that document. It states that two cells carry the work and are never mixed, and that every claim names its cell. No device run exists and the row stays RECORD. |


### Requirement: Cells are never cross-credited
<!-- id: gpu-cell-02 -->

A result in one cell SHALL NOT be cited, transferred or accepted as evidence for the other. A comparison SHALL NOT be assembled from different cells. An upstream support-matrix row SHALL NOT qualify either cell.

#### Scenario: Transfer attempt

- **WHEN** one cell's pass is offered as evidence for the other cell
- **THEN** the claim is rejected and the other cell's row stays `NOT_RUN`

#### Scenario: Mixed comparison

- **WHEN** a comparison samples results from both cells
- **THEN** the comparison is rejected and neither cell's row is advanced by it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gpu-cell-02 | RECORD | `docs/GPU-PLAN.md`, `openspec/changes/product-accelerator/sprint-plan.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that a result observed in one cell is never credited to the other. No device run exists and the row stays RECORD. |


### Requirement: Every hardware claim names its cell
<!-- id: gpu-cell-03 -->

Any hardware statement — supported, verified, parity or performance — SHALL name the cell it was measured on, or SHALL be labelled `NOT_RUN` or unverified.

#### Scenario: Unlabelled hardware claim

- **WHEN** a document or record states a hardware capability without naming the cell
- **THEN** the statement is relabelled or withdrawn

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gpu-cell-03 | RECORD | `docs/GPU-PLAN.md`, `docs/review-2026/g1-platform-review.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that every claim names the cell it came from and that lead-target status is priority, not execution approval. No hardware claim is made and the row stays RECORD. |


### Requirement: A cell with no run does not inherit status
<!-- id: gpu-cell-04 -->

A cell with no run SHALL be `NOT_RUN` for that cell regardless of the other cell's state. One cell's `PASS` SHALL NOT move an unrun cell, and one cell's `FAIL` SHALL NOT transfer.

#### Scenario: One cell green, one unrun

- **WHEN** one cell has a recorded result and the other has none
- **THEN** the unrun cell stays `NOT_RUN` for every gate that would apply to it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gpu-cell-04 | RECORD | `docs/GPU-PLAN.md`, `openspec/changes/product-accelerator/sprint-plan.md` | `docs/GPU-PLAN.md` is the deliverable and the verification: it names this requirement id and the gap-manifest entry binds that document. It states that a cell must earn every claim on hardware the same way the stock driver does and that execution is self-authorized, so no cell inherits status. Both cells have no run and the row stays RECORD. |

