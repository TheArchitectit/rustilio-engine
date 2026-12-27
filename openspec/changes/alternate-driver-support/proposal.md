## Why

RUSTILIO's CUDA backend loads the CUDA userspace library and uses the CUDA
Driver API through `cudarc`. The kernel driver under that userspace can be
NVIDIA's proprietary module or nvdriver, a clean-room `#![no_std]` Rust Linux
kernel driver that runs the unmodified NVIDIA userspace (`libcuda.so`, NVML,
CUDA). The engine cannot currently say which kernel driver it is running on,
and it has no recorded evidence for nvdriver on any device.

This change turns that gap into reviewed material: a fail-closed identity probe,
the surrounding guardrails, a full research set, and an advisory CI-lane
proposal. It does not claim hardware support for nvdriver.

## What Changes

- Add `src/driver.rs`: a pure, total kernel-driver identity probe with an
  injectable file seam, an optional `RUSTILIO_CUDA_DRIVER` assertion, and
  fail-closed enforcement. The probe observes; it never selects a backend.
- Wire the probe into `Cuda::new` after the CUDA library gate and before device
  initialization, and report the observed driver in `Cuda::description`.
- Add `Error::Driver` as a distinct diagnostic class.
- Add policy tests that no workflow or script installs or loads a driver, and
  that top-level docs do not claim unverified driver support.
- Add a `.guardrails/prevention-rules/pattern-rules.json` overlay with four
  driver rules; the integration test is the real enforcement where the scanner
  cannot see a file type.
- Add `docs/research/alternate-driver-support/` (five research documents and a
  synthesis index).
- Propose an advisory, pre-provisioned nvdriver CI lane; do not provision it and
  do not make it blocking.
- Add `scripts/rebuild.py`: every rebuild resolves the live canonical nvdriver
  clone and the official live stable Rust release synchronously, exports the
  exact version, full rustc and Cargo commits, toolchain and a unique target
  directory, and re-verifies both after the run; CI installs nothing.
- Adopt requirement IDs for both capabilities, add `// spec:` source markers,
  and record owner-and-reason `NOT_RUN` dispositions for the three lane
  requirements no test can cover yet.
- Add an agent-executable plan: `tasks.md`, `sprint-plan.md`, six sprint briefs,
  and the repository dispatch guide `openspec/SPRINTS.md`.

## Capabilities

### New Capabilities

- `cuda-driver-selection`: fail-closed CUDA selection, observed-driver
  reporting, and the rule that no selection or probe path mutates the host.
- `nvdriver-ci-lane`: the pre-provisioned-host, no-install, evidence-honest
  contract for a future nvdriver acceptance lane, including the rebuild wrapper
  that binds every run to the current nvdriver and stable Rust identities.

## Impact

Adds one public module and one `Error` variant; the CPU test build and its
existing oracle fixtures are unchanged, with no CPU product backend or fallback.
No new dependency. CUDA hardware parity
for either driver remains `NOT_RUN`; the probe's unit tests are the only
executed evidence in this change.
