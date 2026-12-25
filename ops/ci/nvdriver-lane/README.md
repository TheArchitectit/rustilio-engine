# nvdriver acceptance lane — setup kit (not provisioned)

This directory is the deployment kit for the advisory CUDA lane described in
[`docs/research/alternate-driver-support/04-ci-runner-infra.md`](../../../docs/research/alternate-driver-support/04-ci-runner-infra.md).
Nothing here has been applied to `infra-info`, and no GPU host is enrolled.

The workflow that previously lived under `.github/workflows/` is now the
inert template [`cuda-nvdriver.yml.disabled`](cuda-nvdriver.yml.disabled) in
this directory. It cannot be dispatched from this tree, it is not safe to
dispatch, and it is **not a product dependency**. Do not enable, schedule or
re-enable it as part of ordinary work; that is a separate reviewed step after
the lane's entry criteria are met. The template is an unreviewed historical
draft, not a safe or approved job.

## Safety first

A kernel module is host-global: it cannot be namespaced, containerized or
scoped to a job, so installing it affects every process using the card. Loading
`nvidia_rs` does not unload another driver: the proprietary modules must be
unloaded first, and the two cannot drive the same card at once. **No driver
work is authorized by this kit, and this kit carries no procedure to follow.**
The lane must not be deployed on the development workstation, a shared CI host,
a shared development host, or any host with an interactive user or a model
server. The only shape that could contain a failed bring-up is a disposable
VFIO guest with a single assigned card on a dedicated, single-tenant, headless
physical host; the physical host itself is not a target, and the guest is
discarded after the run. The nvdriver project says the same
(`README.md`, `CONTRIBUTING.md`); a failed bring-up can hang the host or leave
the card unusable until a power cycle.

Pascal GP102 and GP104 parts are excluded from nvdriver's cold-POST opt-in on
master, so they are **not** valid targets for an unattended CI lane; they are
targets for a manual, warm-handoff experiment only.

## What is included

| File | Purpose |
| --- | --- |
| `Containerfile` | Image template: the existing rustilio runner image plus the stock NVIDIA userspace and NVRTC 12.8, with fail-closed build checks |
| `infra-info.patch` (local `infra-info/` drop, not tracked) | Review text for the four `infra-info` changes (lane case, gated inventory, hermetic test, runbook section). **Not applied.** |
| `cuda-nvdriver.yml.disabled` | Relocated workflow template; inert, not dispatchable, not safe to dispatch, not a product dependency |

The merged tree tracks the gate overlays itself: `.guardrails/scope.json`,
`openspec/gate-config.json` and `.guardrails/spec-dispositions.json`;
`.devgate/` holds only untracked optional local tools. The image template
remains reviewable; the relocated workflow is an inert text template, not a
runnable job.

## Historical runbook

The old provisioning and rollback steps in
[`04-ci-runner-infra.md`](../../../docs/research/alternate-driver-support/04-ci-runner-infra.md)
are **historical only**. They described an unprovisioned advisory lane and are
not instructions to execute, not an authorization, and not evidence that any
step was run. This kit deliberately carries no provisioning, enrollment or
rollback procedure, because acting on those steps against the disabled workflow
would be unsafe and unauthorized. If lane work is ever authorized, it needs a
new reviewed change with its own entry criteria, host authorization and
rollback plan.

## What this kit does not claim

No `check-cuda` run under nvdriver exists on any device. The disabled workflow
and the image are a design sketch for producing that evidence, not evidence
itself. Nothing here shows that the lane works, is safe to dispatch, or should
be provisioned.

## Gate suite (adjacent, shared)

The lane image inherits the AIGGP gate toolchain from the base fleet image
([`ops/ci/fleet-image/`](../fleet-image/)); it does not define its own gate
toolchain. The reviewed gate wiring contract — how the 30-gate suite runs on the
fleet runner, and the honest per-gate status — is
[`ops/ci/GATES.md`](../GATES.md). The suite itself is invoked by
[`scripts/run-aiggp-gates.sh`](../../../scripts/run-aiggp-gates.sh). This is
toolchain reuse only and changes nothing here: it does not enable, dispatch or
authorize the lane, and the safety text above still governs.
