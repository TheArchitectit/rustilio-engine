# Agent rules — RUSTILIO

These rules are scoped to this repository. They do not replace
[`CONTRIBUTING.md`](CONTRIBUTING.md) or [`openspec/SPRINTS.md`](openspec/SPRINTS.md);
where they conflict, the narrower rule wins. This file is instruction to agents,
not approved execution: it authorizes no device, driver, build, download, runner,
network or CI action, and reading it is not consent to perform one.

## Default work

The default path is CPU-only: `cargo test --locked` and the three integer
fixtures, with no GPU, CUDA library or downloaded model. A CUDA or driver request
is explicit and fails closed; never add a CPU fallback, weaken a gate, or retry
a red result into green.

## Mandatory nvdriver source gate

This gate applies to **every task that touches nvdriver or the alternate-driver
track**, including review, before any qualification step, and at every evidence
or handoff point. It is synchronous; a background watcher is not evidence.

There is **no frozen nvdriver commit**. Do not commit, pin, vendor or archive a
nvdriver SHA, branch or snapshot in this repository, and do not add a pin file
or submodule. Only the canonical URL lives in code; the default branch and tip
are discovered symbolically on every run. SHAs recorded in the research notes
are historical references, never pins.

1. **At every task start, including review or audit**, refresh and record the
   run-start identity:

   ```sh
   python3 -B scripts/check-nvdriver.py
   ```

   This fast-forwards the dedicated clone to the current canonical tip and
   prints `PASS nvdriver <branch> <sha> up to date` or
   `PASS nvdriver <branch> <sha> advanced from <previous-sha>`.
   Before relying on an earlier claim, also run
   `python3 -B scripts/check-nvdriver.py --expect <prior-claim-sha>`. A mismatch
   invalidates that claim for current use: refresh, re-review and requalify at
   the new identity. The old result may be cited only as history at its exact
   SHA.

2. **Before every qualification, evidence write or handoff**, prove the identity
   did not move while you worked:

   ```sh
   python3 -B scripts/check-nvdriver.py --verify-only --expect <run-start-sha>
   ```

   `--expect` implies verify-only: it queries live upstream, changes nothing in
   the local source, and fails if upstream or the checkout advanced past the
   run-start SHA. This check is mandatory for reviewers and auditors too; there
   is no once-only or long-review exception. Drift invalidates the current
   qualification, evidence or handoff: refresh, record a new run-start SHA, and
   repeat the affected review or qualification. Only exact-SHA historical
   citations survive. A PASS at handoff is the only accepted current provenance
   evidence; quote its full line. The line carries the branch, SHA and status
   only: record the source path, if needed, in local evidence, never in the
   quoted line. Accept no current claim backed by an unverified, dirty or
   substituted checkout.

The source is a dedicated clean clone of
`https://github.com/nvdriver/nvdriver.git` with exactly one remote named
`origin`; `--source PATH` overrides the location, otherwise `$NVDRIVER_SOURCE`,
then the default clone at `~/nvdriver`. That default is not a separately
configured or approved checkout and confers no approval; never point it at a
shared worktree, a development copy or another project's checkout. The clone
must be full (not shallow) and attached to the live default branch; a detached,
sparse, partially cloned or dirty checkout is refused, so a reviewer stays on
the default branch instead of checking out a detached head.

### Failure policy

- Exit 0 (`PASS`) is the only green result. Exit 1 is `FAIL`: drift, a dirty or
  diverged clone, a non-fast-forward refresh, a substituted origin or extra
  remote, or an advanced checkout.
- Exit 2 is `NOT_RUN`: missing git, timeout, or a failed upstream query. Missing
  tooling or network is never a pass and never a waiver.
- There is no skip, bypass or force flag. Do not reset over local work or force
  a green result; review the new upstream commit and rerun from a clean clone.
- The gate never installs, builds or loads anything and never touches a device.
  Hardware remains an independent HOLD: no device, runner or VFIO execution from
  agent work. Negative paths are proven offline with fakes only.

## Evidence and documentation

Label every nontrivial claim inspected, measured, inferred or unverified, with
the command and revision. A result is evidence for the exact SHA it names and
nothing more. Keep hostnames, usernames, personal paths, serials, private IPs
and hardware topology out of docs, tests, issues and evidence. Do not state
that nvdriver or any device is supported without a same-cell recorded pass;
otherwise use `NOT_RUN` or `BEHAVIOR-PENDING` with a real owner.

The full track contract is the OpenSpec change
[`openspec/changes/alternate-driver-support/`](openspec/changes/alternate-driver-support/)
and the priority sequencing in [`docs/GPU-PLAN.md`](docs/GPU-PLAN.md). Neither
grants an approval. The alternate-driver contract requires separate user
approval and does not have it. Publishing any upstream issue or pull request
always requires explicit user approval.

## Claim before you work
Before changing anything for a slice:
  bash scripts/claim-set.sh <SET-ID> --agent <session-id> --operator <github-login>
Any nonzero exit means stop: do not work on that slice.
See what is taken: python3 scripts/claims-status.py
Other commands (works on every branch):
  git show origin/main:scripts/slice_ledger.py | python3 - next
  git show origin/main:scripts/slice_ledger.py | python3 - heartbeat <ID> --agent <session-id>
  git show origin/main:scripts/slice_ledger.py | python3 - submit <ID> --agent <session-id> --evidence <paths>
  git show origin/main:scripts/slice_ledger.py | python3 - release <ID> --agent <session-id> --reason "<why>"
A different session accepts: ... accept <ID> --agent <reviewer-id> --note <reviewer-note-path>
Send a heartbeat at least daily on long work. Add "Slice: SL-nnnn" to commit messages.
Agent ids must not contain host or infrastructure names; the ledger is public.

## Process clarifications (2026-12-27, after the PROC-08..10 review)

Main-line slice work claims with the right base:
  bash scripts/claim-set.sh <SET-ID> --agent <session-id> --operator <login> --base origin/main
(the tool defaults the work branch to research/alternate-driver-support, which
is right for set work and wrong for engine work on main).

Pre-push runs BOTH gates, in this order:
  bash scripts/check-local.sh && DEVGATE_ROOT="$PWD/.devgate" bash scripts/run-aiggp-gates.sh
check-local owns the release cadence (O-REV-5: an over-limit batch is refused),
the floors and the fixtures; the suite owns the AIGGP gates. One checkout per
session: never share a checkout with another session, and verify every push by
the ref's new sha.

## README and release cadence (2026-12-27)

The README is a standing deliverable, not a one-time write. Two rules:

1. **At every release cut** (the O-REV-5 cadence: when the window reaches its
   limit, the release closes it), update the README's status and
   reference-check lines to the measured state of that window — what ran, what
   failed, what is measured. The release note's README summary is mandatory
   (the alpha-releases requirement), and the cut and the README update land in
   the same commit. README and documentation-only updates are pushed directly
   (no pull request).
2. **At every measured milestone** (a contract execution, a device-cell result,
   a portfolio measurement), add a dated line to the README's status section
   before the milestone's evidence is cited anywhere else. Claims stay scoped:
   a reference-side number is a reference-side number; the README makes no
   speed or fit claim the engine has not measured itself.
