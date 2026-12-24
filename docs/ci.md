# CI and the build-host runner lane

`rustilio-engine` runs on the self-hosted fleet. This private repository has no
GitHub-hosted minutes, so every workflow targets a lane label; an absent runner
queues the job rather than silently switching hosts. Nothing in this file
describes a device result: build-host is a CPU node and the CUDA lane is separate.

## Lane

| | |
| --- | --- |
| Host | `build-host` (diskless Debian CI node, local-only on VLAN 30) |
| Runner name | `build-host-build-host-rustilio` |
| Labels | `self-hosted`, `Linux`, `X64`, `ci-runner`, `fleet` |
| Workflow target | `runs-on: [self-hosted, ci-runner]` |
| Image | `localhost/devgate-runner-rustilio:local` — **not on this branch yet** |
| Work dir | `/_work/rustilio` (tmpfs) |
| Credential snapshot | `/var/lib/devgate/runner-config/rustilio` (NFS root) |

The lane is registered in the infrastructure repository:
`scripts/build-host-lane-runner-start.sh` carries the repo/labels/image, and
`scripts/install-build-host-lanes.sh` is the authoritative replica inventory
(`rustilio:1`, base only). Run `scripts/test-build-host-lane-runner.sh` there before
installing. Do not enroll a GPU lane on build-host: it has no GPU, and the GPU lane's
own preflight would fail closed and restart-loop.

Runner state on 2026-12-24, queried read-only: `build-host-build-host-rustilio` was
registered and online with the labels above. No workflow on this line has
executed yet, and none can start from here: `main` carries no `.github/` tree, so
`workflow_dispatch` is unavailable until these files land on the default branch,
and the `push` triggers are `main`-only. Running the lane is queue item 39.

## Workflows on this branch

| File | Trigger | Lane | Role |
| --- | --- | --- | --- |
| `ci.yml` | push/PR to `main`, dispatch | `ci-runner` | The PR gate: fmt, both test suites, Clippy, release build, fixture CLI checks, native-index suite, workflow lint |
| `specs.yml` | push/PR to `main`, dispatch | `ci-runner` | OpenSpec strict validation (pinned CLI) with a non-vacuity guard |
| `guardrails-compliance.yml` | PR to `main`, dispatch | `ci-runner` | Scope, forbidden-file, commit-message and AI-attribution process checks |
| `secret-validation.yml` | push/PR to `main`, dispatch | `ci-runner` | Pinned gitleaks over the pushed range, plus a blocking committed-`.env` check |
| `cuda-nvdriver.yml` | dispatch only | `gpu-nvdriver` | Device acceptance on a pre-provisioned driver host; the host gate is `ops/ci/nvdriver-lane/preflight.sh` (fail closed), and `tests/nvdriver_workflow_policy.rs` keeps the lane manual-only; **never** part of build-host |

`drift-scan.yml` from `work/native-gates-and-bench` is deliberately **not**
brought here. Every one of its steps is a DevGate scanner that needs
`.devgate/`, and it is a nightly `schedule`. On this branch that combination is
a permanently red or empty timer, not a scan. It belongs with the DevGate
submodule wiring, which is the follow-up named below.

## Divergences from `work/native-gates-and-bench`

The lane was wired there first. This branch is a different line (driver research
off `main`), so four cells were adapted rather than copied. Each divergence is
stated with its cause, so nobody later reads a green job as more than it is.

| Cell | On `work/native-gates-and-bench` | Here | Why |
| --- | --- | --- | --- |
| Toolchain probe | exact `rustc 1.100.1` match | floor `rustc >= 1.85`, exact version printed | The pin is a property of the lane image, and `ops/ci/runner/Containerfile` is not on this branch. Pinning a version no image on this line provides would be an unbacked claim. 1.85 is the floor edition 2024 needs. |
| Clippy step | `bash scripts/check-local.sh` | explicit steps, Clippy with `-A clippy::needless_range_loop` | `scripts/check-local.sh` runs Clippy without that suppression and is red on this line at `src/strata_native_index/gqa.rs:148` (pre-existing `needless_range_loop`). The queue recipe already documents the suppression; `-D warnings` stays on for every other lint. When `gqa.rs` is rewritten the suppression goes and this job can call `check-local.sh` directly again. |
| OpenSpec CLI | `@fission-ai/openspec@1.14.3` | `@fission-ai/openspec@1.13.0` | 1.13.0 is the CLI this tree was validated with on this line (`openspec validate --all --strict`, 41 items). Bumping to 1.14.3 is a reviewed change with the negative control re-run, not a side effect of bringing the workflow over. |
| DevGate steps | blocking, `.devgate` submodule present | `NOT_RUN`, no `.devgate` on this branch | See the table below. |

`scripts/lint-workflows.py` is new on this branch: the item gate is "workflow
lint", and no linter existed. It parses every workflow and checks the pins,
lanes, timeouts, trigger allowlist, read-only permissions, script references and
the NOT_RUN rule for `.devgate` steps. It refuses, by construction, the five
shapes that make a self-hosted lane lie: a tag-pinned action, a schedule outside
`drift-scan.yml`, a job on a foreign label, a write-scoped token, and a `.devgate`
step that would read as green without running.

## Gate cells that are NOT_RUN here

Exact blocker, in every row: **`.devgate/` is absent.** It is a submodule of the
separate, private DevGate framework repository; this branch has no `.gitmodules`
and no `.devgate/` entry, and automated runs may not clone or vendor it. The
queue rule this follows is explicit: "DevGate scanners are `NOT_RUN` where
`.devgate/` is absent; Rust and OpenSpec gates must pass"
(`openspec/AUTOMATED-RUN-QUEUE.md`, "Hard rules").

| Cell | Workflow | Status |
| --- | --- | --- |
| Strict-validation negative control | `specs.yml` | NOT_RUN — `.devgate/scripts/specs-validate-negative-control.sh` absent |
| Requirement-ID traceability | `specs.yml` | NOT_RUN — `.devgate/scripts/spec_traceability.py` absent |
| Spec gap scan | `specs.yml` | NOT_RUN — `.devgate/scripts/spec_gap_scan.py` absent |
| Pushed-range secret scan | `secret-validation.yml` | NOT_RUN — `.devgate/scripts/secret-scan.sh` absent (the committed-`.env` check still blocks) |
| Pattern scan, regression check, silent-success scan | not wired | NOT_RUN — `.devgate/scripts/*` absent, and `drift-scan.yml` is not brought over |

The loss worth naming: without the negative control, a passing `specs.yml` run
shows the tree is well-formed, not that the validator would refuse malformed
material. `.guardrails/openspec/gate-config.json` stays inert for the same
reason — the traceability tool reads `<root>/openspec/gate-config.json`.

## Runner image requirements

The stock `actions-runner` image has no Rust toolchain. `ops/ci/runner/Containerfile`
on `work/native-gates-and-bench` adds, over the pinned base digest:

- rustc/cargo with rustfmt and clippy;
- build-essential, pkg-config and libssl-dev for Candle and transitive crates;
- Python 3, jq, curl, git;
- Node 20, gitleaks 8.30.1 and openspec for the guardrails and specs workflows;
- **PyYAML 6.0.5** for `scripts/lint-workflows.py` (new requirement on this
  line; `ci.yml` installs it pinned if absent, so the image carrying it removes
  that network step).

The image is not on this branch. Until it is, `ci.yml` probes the toolchain it
finds and prints the exact versions, and no workflow here claims the pinned
image ran.

## Gates

`bash scripts/check-local.sh` is the authoritative local gate: formatting, both
test suites, Clippy with `-D warnings`, the optimized all-feature build, and the
three fixture CLI checks. On this line that script is red at
`src/strata_native_index/gqa.rs:148` for the pre-existing `needless_range_loop`
lint; `ci.yml` therefore runs the same sequence with the single documented
suppression instead of calling the script. A red gate is a real result; no
workflow retries or weakens a step.

Guardrails and AIGGP are wired upstream as a submodule at `.devgate/` (the
framework repository) with this repository's overlay under `.guardrails/`. On
this branch the overlay's own content — `scope.json`, the four prevention rules
and the three `NOT_RUN` dispositions — is present and enforced by
`cargo test` (`tests/driver_lane_policy.rs`), while the DevGate scanners are
NOT_RUN as recorded above. The OpenSpec tree remains authoritative in
`openspec/`.

## Follow-ups

1. Bring `ops/ci/runner/Containerfile` and the exact toolchain pin onto this
   line, then tighten the probe back to an exact match.
2. Add the `.devgate` submodule (or vendor the five scripts) and flip the
   NOT_RUN cells to blocking; re-run the strict-validation negative control when
   the OpenSpec pin moves to 1.14.3.
3. Rewrite `gqa.rs:148` and drop the Clippy suppression from `ci.yml`.
4. Bring `drift-scan.yml` only after (2), with the DevGate scanners available.
   Keep it off the device lane.
