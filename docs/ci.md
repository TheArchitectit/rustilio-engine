# CI and the CI03 runner lane

`rustilio-engine` runs on the self-hosted fleet. This private repository has no
GitHub-hosted minutes, so every workflow targets a lane label; an absent runner
queues the job rather than silently switching hosts.

## Lane

| | |
| --- | --- |
| Host | `ucs-ci03` (diskless Debian CI node, local-only on VLAN 30) |
| Runner name | `ucs03-ci03-rustilio` |
| Labels | `self-hosted`, `Linux`, `X64`, `devgate-rustilio`, `fleet` |
| Workflow target | `runs-on: [self-hosted, devgate-rustilio]` |
| Image | `localhost/devgate-runner-rustilio:local` |
| Work dir | `/_work/rustilio` (tmpfs) |
| Credential snapshot | `/var/lib/devgate/runner-config/rustilio` (NFS root) |

The lane is registered in the infrastructure repository:
`scripts/ci03-lane-runner-start.sh` carries the repo/labels/image, and
`scripts/install-ci03-lanes.sh` is the authoritative replica inventory
(`rustilio:1`, base only). Run `scripts/test-ci03-lane-runner.sh` there before
installing.

## Runner image requirements

The stock `actions-runner` image has no Rust toolchain. `ops/ci/runner/Containerfile`
adds, over the pinned base digest:

- rustc/cargo **1.100.1** with rustfmt and clippy (the toolchain the local gate
  was verified against);
- build-essential, pkg-config and libssl-dev for Candle and transitive crates;
- Python 3, jq, curl, git;
- Node **20.20.2**, gitleaks **8.30.1** and openspec **1.14.3** for the
  guardrails and specs workflows.

The image fails its own build if a required binary is missing or the versions
drift. Build on ucs03 and load into CI03 (CI03 has no reachable podman store):

```sh
podman build -t localhost/devgate-runner-rustilio:local ops/ci/runner
podman save localhost/devgate-runner-rustilio:local | ssh root@<ci03-ip> podman load
```

Then install the updated wrapper and inventory on CI03 and start
`ci03-lane@rustilio.service` (see the infrastructure runbook).

## Gates

`bash scripts/check-local.sh` is the authoritative local gate: formatting, both
test suites, Clippy with `-D warnings`, the optimized all-feature build, and the
three fixture CLI checks. CI runs the same script after a toolchain probe, then
the explicit `strata-native-index` suite. A red gate is a real result; the
workflow does not retry or weaken a step.

Guardrails and AIGGP are wired as a submodule at `.devgate/` (the framework
repository) with this repository's overlay under `.guardrails/`. The workflows
are `specs`, `secret-validation`, `drift-scan` and `guardrails-compliance`;
they run on the same lane. The
OpenSpec tree remains authoritative in `openspec/`; the overlay adds only
gate configuration and project failures.
