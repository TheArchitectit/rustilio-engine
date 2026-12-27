# Alternate driver support — research index

**Date:** 2026-12-23
**Status:** research only. No driver installed, no module loaded, no GPU state touched.
**Status updated:** 2026-12-26 — lane-policy and evidence-harness maintenance only; hardware parity remains `NOT_RUN`.

> **Base note (2026-12-23):** this branch is based on `origin/main` (`e56141429d717fccb29237f02e6ee4af7dcee616`),
> not on the CI-wiring branch. This tree therefore has **no tracked `.devgate`
> submodule**, **no `.github/workflows/specs.yml`**, **no `docs/ci.md`** and
> **no `.guardrails/scope.json`**; the build-host lane, the DevGate scripts and the
> specs workflow live on `work/native-gates-and-bench`. What is here is
> additive: the overlay rules (`.guardrails/prevention-rules/pattern-rules.json`),
> the disposition ledger (`.guardrails/spec-dispositions.json`),
> `openspec/gate-config.json`, the `cuda-nvdriver` workflow, the Rust
> probe/tests and the OpenSpec change. Until that wiring merges, the
> DevGate-only scanners are **inert** on this tree — the rules and the ledger
> are staged, not enforced. No claim below depends on them, and the hardware
> non-claim stands either way.
>
> **Update (2026-12-25):** `.guardrails/scope.json` (with `size_overrides`),
> the overlay rules and the disposition ledger are now tracked on this branch
> (`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`), and the DevGate scanners run green **locally** against an
> untracked `.devgate/` clone of the AIGGP framework (PREVENT-SUB-001: never
> commit it). CI still runs no DevGate scanner — `specs.yml` and `docs/ci.md`
> remain on `work/native-gates-and-bench` (PR #1) — so the accurate claim is
> now "wired and locally enforced, not CI-enforced". The hardware non-claim
> stands either way.
>
> **Update (2026-12-26):** the lane-policy detector now normalizes space/tab
> runs before matching, the host-mutating runbook is explicitly owner-token-gated,
> and the nvdriver evidence-harness scripts are tracked. The targeted policy
> suite passes 4/4. No driver, module, device or service state changed; hardware
> parity remains `NOT_RUN`.

**Question:** can RUSTILIO's CUDA backend run on nvdriver (the clean-room Rust
Linux kernel driver) instead of NVIDIA's proprietary kernel module, and what
must be true before that claim may be made?

## Bottom line

1. **The userspace is the same.** nvdriver runs the unmodified NVIDIA userspace
   (`libcuda.so`, NVML, CUDA). `cudarc` loads the same library on either driver.
   The engine can **observe** the kernel driver; it cannot and should not
   "select" a second userspace backend. A probe that records identity and
   enforces an operator assertion is the correct seam.
2. **The engine's CUDA surface is small.** One primary context, one stream,
   sub-300 KB allocations, PTX module load, three launches, copies and
   `cuStreamSynchronize`. No UM, graphs, P2P, cuBLAS, NVENC or ECC. That makes a
   trial cheap — but `cuDevicePrimaryCtxRetain` is exactly the step that fails
   on GP106 under nvdriver master (`cuInit`/context error 999).
3. **This host is the hard case, not the easy one.** Both cards are Pascal:
   GP102 GTX 1080 Ti and GP104 GTX 1080, sm_61. nvdriver marks Pascal "partial
   hardware coverage"; on master it refuses every GP102 and the GTX 1080
   (`0x1b80`) on its cold-POST path, and the one GP104 CUDA report is a
   branch build with a stock warm handoff and parameters absent from master.
4. **The engine has never executed its own Pascal path on any driver.** All
   recorded CUDA evidence is offline Ada (`compute_89`) compilation. A driver
   swap now would confound two unknowns; the proprietary baseline must be
   captured first.
5. **Verdict: research-only, VFIO-only, one card at a time.** Do not install
   nvdriver on the desktop workstation, on `build-host`, or on any shared runner.
   A kernel module is host-global and cannot be namespaced; a failed bring-up
   can hang the host or leave the GPU unusable until a power cycle.
6. **What landed in this branch is the safe 20%:** a fail-closed identity probe,
   its unit tests, policy tests that no CI script installs or loads a driver,
   overlay guardrail rules, a full OpenSpec change, five research documents, and
   an **advisory, unprovisioned** GPU-lane design. No hardware claim.

## Documents

| File | Words | What it establishes |
| --- | ---: | --- |
| [`01-nvdriver-platform.md`](01-nvdriver-platform.md) | 9,516 | What nvdriver is, its two boot paths, Pascal/GP102/GP104 evidence, version model, install/Secure Boot/firmware, security and trust model, risk register |
| [`02-cuda-path-compatibility.md`](02-cuda-path-compatibility.md) | 8,892 | Call-by-call audit of `src/cuda.rs` against the driver ABI, PTX/NVRTC ownership, discovery traps, a per-call compatibility matrix and minimal probe |
| [`03-engine-integration-design.md`](03-engine-integration-design.md) | 11,344 | Three integration approaches, the probe contract, error taxonomy, test matrix, and why observation beats selection |
| [`04-ci-runner-infra.md`](04-ci-runner-infra.md) | 12,030 | Host options, container/device contract, runner enrollment, install/rollback runbook, acceptance gates, workflow, and the infra-info patch (not applied) |
| [`05-spec-guardrails-aiggp.md`](05-spec-guardrails-aiggp.md) | 10,685 | OpenSpec modelling, the inert gate-config finding, guardrail rules and what they cannot scan, evidence honesty, four-gate audit |

Total research prose: **52,467 words** (`wc -w`, five files, measured
2026-12-23), before this index; the floor is ≥8,000 per document and ≥40,000
total.

## Measured host facts

| Fact | Value | How |
| --- | --- | --- |
| Kernel | `7.3.9-1-cachyos` | `uname -r` |
| GPUs | GP102 `10de:1b06` GTX 1080 Ti; GP104 `10de:1b80` GTX 1080; both sm_61 | `lspci -nn`, `nvidia-smi` |
| Proprietary driver | `580.196.11` | `/proc/driver/nvidia/version` |
| `nvidia-smi` CUDA maximum | `13.0` (not the toolkit version) | `nvidia-smi` |
| CUDA toolkit | `12.9.2`; NVRTC `12.9.86` | toolkit metadata; `libnvrtc.so.12` |
| Engine evidence | offline Ada `compute_89` only; runtime builds `compute_61` | `README.md`, `src/cuda.rs` |
| Secure Boot | off; `mokutil` absent | `mokutil --sb-state` (absent), kernel config |
| `CONFIG_MODVERSIONS` | unset, so nvdriver's stock-module bridges cannot build; `BUILD_BRIDGES=0` is mandatory | `/proc/config.gz` |
| nvdriver reference | `1980a84` (shallow clone) | `/tmp/nvdriver-src` |

The README's CUDA acceptance requires a 12.8 Update 1 NVRTC. The host's 12.9
toolkit is newer and not the documented pin; that is a separate drift to resolve
before any acceptance run.

## Why nvdriver is not a second backend

nvdriver replaces the kernel module, not `libcuda`. Context creation, memory,
module load and launch go through the same stock userspace. There is therefore
no separate "nvdriver backend" to compile or select. The correct engine change
is a probe that:

- classifies the `/proc` banner first (nvdriver's banner still starts
  `NVRM version:` and carries `(nvdriver clean-room Rust)`; the marker must be
  checked first),
- falls back to `/sys/module` presence only when the banner is unreadable,
- treats "cannot tell" as a value (`Unknown`), not an error,
- fails only when the operator asserted a kind with
  `RUSTILIO_CUDA_DRIVER=proprietary|nvdriver`, and never falls back to CPU.

This is implemented in `src/driver.rs`. `Auto` is informational; `Require(k)`
fails on ignorance or a different known kind. A non-UTF-8 or unknown value is a
hard error, not a silent `Auto`.

## What is implemented in this branch

Presence, with local enforcement: the files listed here exist in the tree and
the DevGate scanners run green locally against the untracked `.devgate/` clone,
but no specs workflow runs them in CI yet (see the base note). The one artifact that *does* gate is `tests/driver_lane_policy.rs`,
which runs under the existing `cargo test --locked` in `scripts/check-local.sh`.

- `src/driver.rs` — pure `classify`, injected `ProbeSources`, `parse_policy`,
  `detect`, `enforce`, `resolve_from`; wired into `Cuda::new` after the library
  gate and before device initialization. `Cuda::description` reports
  `driver=<kind> (<source>)`.
- `Error::Driver` — a distinct diagnostic class.
- `tests/driver.rs` — 16 unit tests over the pure surface.
- `tests/driver_lane_policy.rs` — no driver install/load in workflows or
  scripts; the four overlay rules exist; top-level docs carry no unqualified
  claim; zero-input runs fail.
- `.guardrails/prevention-rules/pattern-rules.json` — four overlay rules.
- `openspec/changes/alternate-driver-support/` — two capability deltas with
  requirement IDs, design, traceability, a six-sprint plan, and
  `openspec/SPRINTS.md` as the repository dispatch guide. `openspec/
  gate-config.json` is advisory; three `NOT_RUN` dispositions carry an owner and
  reason.
- `.github/workflows/cuda-nvdriver.yml` — manual-only, distinct `gpu-nvdriver`
  label, fail-closed preflight, the existing `check-cuda` gate.
- `ops/ci/nvdriver-lane/` — the runner image template, the infra-info patch
  (not applied) and the operator README.

## Execution plan (for agents)

The change is now executable without re-deriving the design:

| Read | For |
| --- | --- |
| `openspec/SPRINTS.md` | roles, branch policy, claim/audit/commit flow |
| `openspec/changes/alternate-driver-support/tasks.md` | the work queue and checked truth |
| `.../sprint-plan.md` | route, dependencies, owners, exit gates |
| `.../sprints/01..06-*.md` | self-contained per-sprint runbooks and commands |

Sprint 01 is done. Sprints 02–06 are blocked on approved hardware, a dedicated
GPU host/VM, or owner decisions D-4/D-5 — not on code. No agent should start a
sprint whose entry criteria are unmet; report `BLOCKED` with the named blocker.

## What is deliberately not claimed

- No nvdriver + Pascal run exists. Hardware parity is `NOT_RUN` /
  `BEHAVIOR-PENDING`, owner **TBD (D-4)**.
- The lane is not provisioned; its inventory entry is gated and disabled on
  build-host (which has no GPU).
- nvdriver's feature unlocks (P2P, BAR1, NVENC, ECC, tuning) do not help an
  FP32 inference engine. The measured Pascal effects are negative or neutral:
  fixed ~1733 MHz versus stock Boost, GP106 FMA −8.8%, usable VRAM 427–436 MiB
  lower.
- The current rustilio lane cannot host the gate: build-host has no GPU, and the
  runner image has no NVIDIA userspace, NVRTC or kernel headers.

## Guardrail findings that changed the wiring

- `.guardrails/openspec/gate-config.json` is **inert**: the traceability tool
  reads `<root>/openspec/gate-config.json`, which does not exist. Do not treat
  the overlay file as a switch.
- The pattern scanner walks only source extensions; it never reads `.sh`,
  `.yml` or `.md`. A "no driver install in CI" pattern rule alone is dead. The
  real enforcement is `tests/driver_lane_policy.rs`.
- Requirement markers must be column-0 preamble comments to be discovered;
  eight existing `# spec:` lines are indented job comments and bind nothing.
- The change stays **active**. There is no `openspec/specs/`, `archive/`,
  `INDEX.md` or `CHANGELOG.md` target in this repository yet, so the archive
  ceremony is not performed here.

## Falsifiable next experiment

**H1:** on a disposable VFIO guest on `0000:01:00.0` (GP102), nvdriver
`1980a84` built for this kernel, loaded with `runtime_engines=1`,
`pci_target`, and `driver_version=580.196.11`, after a stock 580.196.11 warm
handoff, runs `check-cuda 0` to `CUDA parity PASS` with exit 0.

Falsified by any of: context creation 999, a non-zero RM status on the
context/alloc/module paths, a launch or sync error, a delta outside
`1e-5 + 1e-5·|cpu|`, or a hang/timeout. Run stock first in the same guest; stop
at the first hang and power-cycle the guest, not the host. Full procedure and
evidence list: [`01-nvdriver-platform.md`](01-nvdriver-platform.md) §15 and
[`04-ci-runner-infra.md`](04-ci-runner-infra.md) §12.

## Owner decisions

| ID | Decision | Default |
| --- | --- | --- |
| D-4 | Owner and expiry of the hardware `NOT_RUN` row | anonymous → gate debt |
| D-5 | Promote the nvdriver lane to blocking, and on which green run | advisory indefinitely |
| D-6 | Archive this change after the research, or keep it active until a lane exists | keep active |
| D-1 | Adopt `<!-- id: -->` markers for this capability (Phase 1) | **adopted for this capability**; other packages stay heading-only |
| D-2 | Gate-config path, if Phase 2 is ever enabled | `openspec/gate-config.json` |
| D-3 | Keep the tracked `.devgate` submodule (contradicts `PREVENT-SUB-001`) | keep; separate change |

## Recommendation

Keep this as a research track. If a clean H1 pass appears on master, build the
lane on a dedicated GPU host or VFIO guest and only then consider a model-level
comparison. Until then, the engine's honest position is: it can tell you which
kernel driver it is on, it will fail closed if you assert the wrong one, and it
has no evidence that either driver runs its Pascal path.
