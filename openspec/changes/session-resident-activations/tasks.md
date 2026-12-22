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
