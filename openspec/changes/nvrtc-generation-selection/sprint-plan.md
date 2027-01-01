# Sprint plan — nvrtc-generation-selection

**State:** implemented, pending independent audit + in-envelope device evidence.
The offline code and its unit tests are committed at HEAD. The device portion of
the 2026-12-24 cell was recorded on a bare-metal desktop outside the project's
device envelope and is retained as labelled history only; it supports no
envelope-gated, release or qualification claim.

**Work queue:** [`tasks.md`](tasks.md). A checked box means offline or in-code
evidence at HEAD. All seven task boxes are unchecked at HEAD; the device run, the forced-driver negative and the QA record are the three rows that still need an in-envelope run;
they stay open until an in-envelope (bare-metal, approved-hardware) run exists.

**Spec:** [`specs/nvrtc-generation-selection/spec.md`](specs/nvrtc-generation-selection/spec.md).
**Trace:** [`traceability.md`](traceability.md).

## Exit

- Independent audit of `src/nvrtc_compat/`, `src/cuda.rs`, the cited unit tests
  and this package returns PASS.
- An approved in-envelope device run reproduces the mixed-toolkit selection and
  the forced-driver negative, with the selected generation reported.

Until both hold, the package stays implemented-and-unproven for any device or
release claim. The writer is never the auditor; a sprint with no independent
audit is not done.
