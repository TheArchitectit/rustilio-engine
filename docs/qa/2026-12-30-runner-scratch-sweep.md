# Runner scratch sweep — the SIGBUS cause, the fix, and the upstream mechanism

[measured: `podman exec <lane> df -h /tmp`, `du -sh /tmp` on
2026-12-30; `git ls-remote origin main` on the framework repo]

## The failure

The fleet lane `rustilio-ci-1` died in `cargo test` with
`collect2: fatal error: ld terminated with signal 7 [Bus error]`, the
lld-mmap-a-full-filesystem signature. Earlier the same class had been blamed
on the ext4 root reservation and fixed with `tune2fs -m 1` (227 GB usable).
That fix held — the reservation is 1% today (`Reserved block count: <reserved-block-count>`)
— yet the failure returned, because the cause had changed.

## The measured cause

On the lane: `overlay 2.9T 2.7T 200G 94% /` and **`/tmp` = 279 GB** of
`rustilio-rebuild-target-*` directories, 23 of them, the oldest from
2026-12-28. Nothing ever removed them. Two orphan sources, both named by the
lane's own scripts:

- `rebuild.py` mkdtemps a per-run target and rmtree's it in a `finally`, so a
  cancelled or killed job orphans the target;
- `run-aiggp-gates.sh` mktemp -d's a per-gate log directory and never removes
  it. Five cancelled gate jobs in this window left their dirs behind.

The reservation was never the second-order problem. Unswept build output was.

## The immediate fix (measured)

`podman exec <lane> rm -rf /tmp/rustilio-rebuild-target-*`:
`/tmp` 279 GB → 48 MB, the host volume 94% → 84% (478 GB free).

## The durable fix (upstream, deployed)

`scripts/runner-scratch-sweep.py` in
`TheArchitectit/AIGGP-Agentic-Framework`, mounted read-only into the lane and
invoked by `ACTIONS_RUNNER_HOOK_JOB_COMPLETED` after every job. It removes
only the two orphan prefixes, skips any directory a live process is using
(cwd/root/open-fd under `/proc`) or modified in the last 30 minutes, and
always exits 0 so cleanup never masks a job's own result. Its test file
`scripts/test_runner_scratch_sweep.py` proves six properties, including that
a prefix merely *contained* in a name is untouched and a directory with a
live process inside is kept.

Upstream commits: `43b678bff7d2292cda4ab3cf74912696549b1fac` (the tool), `8529db2139d85180319b212131dde7a59ad64568` (mount inside
`[Container]`, literal host path, exec bit on the test file). Local gates at
each: charset/corruption/encoding/exec-bits OK — 3498 files.
Deployment on the lane: `podman exec <lane> env` reports the
hook, and a manual sweep prints `would free 0.0 GB in 0 directories on
<lane-id>` (the lane's own name, read from the environment).

## Two deployment traps recorded

- quadlet only honours `Volume=` and `Environment=` inside `[Container]`; a
  block appended after `[Install]` is silently ignored.
- `%h` is not expanded in `Volume=` on podman 4.9; the mount must name a
  literal host path.

No gate was weakened, no job result was retried into green, and no branch
was removed by this record. The next sweep runs after every job on the lane.

## Follow-up: the lane's registration was dead server-side

[measured: `journalctl -u <lane unit>`, the GitHub runner API]

The scratch cleanup did not by itself bring ci-1 back: its next battery still
died at link time with no `totals:` line and no gate report. The lane's own
log explains why, and it is not a disk problem at all:

> Failed to create a session. The runner registration has been deleted from
> the server, please re-configure. Runner registrations are automatically
> deleted for runners that have not connected to the service recently.

The runner then exits and systemd restarts it (restart counter 12,953), so
the lane is permanently activating/auto-restart and can never finish a job.
The registration on the repo's runner list was stale: GitHub kept showing the
lane `online`, so jobs kept being assigned to a lane whose own server-side
registration no longer exists.

**The fleet-level fix (measured).** `gh api -X DELETE
repos/TheArchitectit/rustilio-engine/actions/runners/22` removed that stale
registration. Only the healthy lane now carries the repo's
`<lane label>` label, and the next dispatched battery went to it
(run id 52816319309 on runner `rustilio-ci-2`, started 18:46:17Z). Re-registering
the lane on <diskless host> is a separate operator action (`<lane reconfigure script>`
reconfigure with a fresh token, per the <diskless host> runner-restart runbook entry `d3a02f3490aeb87a413bf1986f9f75784f871827`); this record does not claim
that the lane was re-registered or that its Bus error cause was finally
isolated — only that jobs no longer route to a lane with a dead registration.

**Authorization note.** The stale registration removal is a fleet cleanup of a
server-deleted registration — it claims no new runner, issues no token and
touches no device. The operator instruction for this work is the owner's
direct request on 2026-12-30 to fix the runner (more disk space or a rebuild)
and to move the workload onto the NFS-backed lane; this record documents that
action only. No driver install, module load, reset, reboot or power cycle is
performed or claimed.
