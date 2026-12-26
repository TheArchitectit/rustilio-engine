# Tasks

**Status:** offline work is done and recorded 2026-12-22
(`docs/qa/2026-12-22-resident-activations.md`). The hardware exit gate — an
approved device run with actual metrics and zero exit — is **NOT_RUN**; blocker:
the hardware hold and the absent alternate-driver contract approval; a
qualification run needs recorded safety approval on an approved host. The D-4
settlement (owner `rustilio maintainers`, expiry `2027-01-25`, settled
2026-12-26) owns the row. The checked boxes record offline CPU,
tooling and compilation work; they do not satisfy the device exit.

## 1. Plan and CPU oracle
- [x] Reproduce Drop 02 gates against its pinned commit.
- [x] Define shape, original-input and workspace contracts before changes.
- [x] Cover checked layout, known FP32 values, independent CPU workspaces and invalid inputs.

## 2. CUDA and fixture wiring
- [x] Compile CUDA pointwise kernels and wire one input/output transfer around device-only intermediate work.
- [x] Route all prepared fixtures through the shared pipeline; preserve unprepared reference behavior.
- [x] Prove host functional gates, compile all CUDA entry points, and stage hardware acceptance.

## 3. Release review
- [x] Review requirement-to-test trace and check exact executable behavior before packaging.
- [x] Import the actual cumulative archive into a clean clone of the pinned remote main, run the deterministic local gate and verify no changes to remote.
- [x] Record actual hardware acceptance outcome separately from offline compilation.
