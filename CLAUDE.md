# Agent rules — RUSTILIO

These rules are scoped to this repository. They do not replace
[`CONTRIBUTING.md`](CONTRIBUTING.md) or [`openspec/SPRINTS.md`](openspec/SPRINTS.md);
where they conflict, the narrower rule wins. This file is instruction to agents,
not approved execution: it authorizes no device, driver, build, download, runner,
network or CI action, and reading it is not consent to perform one.

**Work runs autonomously.** The
[autonomous work model](docs/AUTONOMOUS-WORK-MODEL.md) is how this repository
operates: the AI runs every task end to end and self-authorizes execution —
including device, driver and qualification work with self-managed safeguards —
without pausing for human approval. The human is an architect who sets
direction, not an approver who gates steps. Honesty rules (no false green,
exact-SHA evidence, real `NOT_RUN`) stay in force: they shape how results are
reported, never whether work proceeds. Where an older note gates a task behind
an approval or a hold, the autonomous model supersedes it.

## Default work

Product inference is GPU-only on open GGUF weights; RAM and SSD are staging
tiers inside a run. The CPU path is the test phase only — fixtures, prototypes
and the independent oracle — not a product backend, serving mode or fallback.
The default check path is CPU-only: `cargo test --locked` and the three integer
fixtures, with no GPU, CUDA library or downloaded model. A CUDA or driver request
is explicit and fails closed; never add a CPU product backend, serving mode or
fallback, weaken a gate, or retry a red result into green.

**Model work is checked on the device, not on the CPU.** The CPU suite above
proves the engine builds and its unit tests hold. It is not where a model
adapter is validated. A model adapter is proven by running its layer on the
GPU against an independent oracle (a stdlib-only reference that reads the raw
GGUF and does the math), not by CPU reference runs against the same file.
CPU controls on real model files are run once at the end of a change to
confirm nothing drifted, not in the loop. Do not add a CPU control to prove a
device path; run the device path against the oracle instead.

## Multi-model naming

The platform serves many models. Cross-model modules carry no model name and
hold no model facts; single-model adapters carry their model's name; a family
module carries the family name and lists its models in its module docs. A new
model gets its own adapter set and never grows another model's files. The full
rule is in
[`CONTRIBUTING.md`](CONTRIBUTING.md#naming-on-a-multi-model-platform).

## Product GPU gate and sequencing

A P5.2 same-cell GPU qualification is mandatory before P6.1: no P6.1 release row
is PASS without a P5.2 PASS recorded in the same qualification cell, and a result
from another cell never cross-credits it (D-REV-3). The independent stock
P5.1a/b controls and a current same-cell nvdriver PASS stay mandatory in
addition, never replaced or waived (D-REV-4); a failure on either arm stops the
P5 row. Hardware and the alternate driver are self-authorized work: the AI
prepares its own safeguards (recovery plan, watchdog, verification), then
executes on the named cell and records the result at the exact SHA. Qualification,
model-workload and unattended device runs execute bare metal on the approved
machine that owns exactly one GPU; the run is a driver (engine) process started
from a tracked procedure and nothing else on the machine is changed. No
container, VM or passthrough guest is a run target; container support is future
work only and is not built toward. Supervised fixture-parity device-lane checks
are the only other class and feed no P5 row. No driver install, module load,
reset, reboot or power cycle happens outside the approved window.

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

The source is a dedicated, explicit, per-session full clean clone of
`https://github.com/nvdriver/nvdriver.git` with exactly one remote named
`origin`, exported as `NVDRIVER_SOURCE` (or passed with `--source PATH`). Do not
rely on the fallback default path: it is not a separately configured,
per-session or approved checkout, and another session's clone is not a source.
Never point the gate at a shared worktree, a development copy or another
project's checkout. The clone must be full (not shallow) and attached to the
live default branch; a detached, sparse, partially cloned or dirty checkout is
refused, so a reviewer stays on the default branch instead of checking out a
detached head.

### Failure policy

- Exit 0 (`PASS`) is the only green result. Exit 1 is `FAIL`: drift, a dirty or
  diverged clone, a non-fast-forward refresh, a substituted origin or extra
  remote, or an advanced checkout.
- Exit 2 is `NOT_RUN`: missing git, timeout, or a failed upstream query. Missing
  tooling or network is never a pass and never a waiver.
- There is no skip, bypass or force flag. Do not reset over local work or force
  a green result; review the new upstream commit and rerun from a clean clone.
- The gate never installs, builds or loads anything and never touches a device
  itself. Device, runner and VFIO execution is self-authorized work: the AI sets
  up its own safeguards and executes on the named cell, then records the result
  at the exact SHA. Negative paths are proven offline with fakes
  only.
- A `PASS` names the source tree only. The source tree, the built and installed
  module and the loaded, running module are distinct objects; a source check
  supports no claim about an installed or running module.
- Replaying a historical command or `PASS` at an old SHA reproduces history at
  that SHA. It is never current evidence and does not replace the run-start and
  handoff checks above.

## Before every rebuild

Every rebuild is one wrapped run; the authoritative section is
[`CONTRIBUTING.md`](CONTRIBUTING.md#before-every-rebuild). The interface is

```sh
python3 -B scripts/rebuild.py -- COMMAND
```

It wraps the whole command, including `cargo test --locked`, fixture runs and
`bash scripts/check-local.sh` (which wraps the cargo sequence itself). At run
start and again after the command it requires, synchronously, the latest
canonical nvdriver tip (a fresh `scripts/check-nvdriver.py` identity on the
explicit per-session clone exported as `NVDRIVER_SOURCE`) and the latest
official stable Rust (local `rustup update stable --no-self-update`, the official
live manifest, and the actual `rustc -Vv`, `cargo -Vv`, `rustfmt` and Clippy
identities). There is no permanent pin and no stale or offline fallback; a
failed live query is `NOT_RUN`, not a pass. The wrapper sets `RUST_VERSION`,
rustc's `RUST_COMMIT` and Cargo's distinct `CARGO_COMMIT` for the image build
arguments and assigns a unique
`CARGO_TARGET_DIR`. Each session owns its checkout, claim, writable Rustup and
Cargo home, nvdriver clone and target directory. CI requires the exact
preinstalled current toolchain and installs nothing; CI is wired but unenrolled
and unproven, so a green workflow is not evidence until its report lines exist.

## Evidence and documentation

Label every nontrivial claim inspected, measured, inferred or unverified, with
the command and revision. A result is evidence for the exact SHA it names and
nothing more. Keep hostnames, usernames, personal paths, serials, private IPs
and hardware topology out of docs, tests, issues and evidence. Do not state
that nvdriver or any device is supported without a same-cell recorded pass;
otherwise use `NOT_RUN` or `BEHAVIOR-PENDING` with a real owner.

Tested before done: a behavior is claimed only with named tests that were
executed and pass at that exact commit — on the check path and on a GPU — and the
acceptance record carries both in `Tests executed:` and `GPU tests executed:`
sections the gate resolves in the accepted tree. A missing leg leaves the
partition unaccepted, never accepted with a pending note. Anything not executed is
unclaimable and an open finding with an owner — never a footnote and never
"deliberately not tested". The rule covers supervised GPU test execution and
self-authorized device work: driver install, module load, reset, reboot and
qualification are in scope — the AI sets up its own safeguards and executes,
then records the result at the exact SHA
([spec](openspec/changes/test-evidence-discipline/specs/test-evidence/spec.md)).

The full track contract is the OpenSpec change
[`openspec/changes/alternate-driver-support/`](openspec/changes/alternate-driver-support/)
and the priority sequencing in [`docs/GPU-PLAN.md`](docs/GPU-PLAN.md). Neither
grants an approval. The alternate-driver track is self-authorized work: the AI
runs it end to end on the named cell with its own safeguards. Publishing
any upstream issue or pull request always requires explicit user approval.

## Claim before you work

Follow the [agent handoff](docs/HANDOFF.md), including its separate agent and subagent check-ins.
Use `python3 -B scripts/collaboration.py status` to see holders, sessions and blockers;
`next` lists eligible PTs. Run `python3 -B scripts/collaboration.py checkout PT-nnnn --agent <id>`
before editing; it generates the dated, unique `work/` branch name. A nonzero exit means stop. Keep the claim handle in this checkout,
use public session labels, heartbeat daily and include `Slice: SL-nnnn` in commits.
Only a partition (PT-nnnn) is claimable; a slice alias or SL-nnnn is refused with exit 2. There is no integration claim. A claim is a 24-hour lease, not ownership: another session may release it after 24 hours without activity, and the lead may release it earlier only with `release --override --reason`, which records the override and reason in the ledger. Active delegated sessions still block release, and no override authorizes device, model or driver work. `depends_on` is route metadata, not a claim gate: one partition never waits for another to be accepted, while an explicit `blocked_on` hold still applies.

Never leave a commit local-only. Push the work branch, verify its exact SHA, submit
with `check-in` and obtain independent review. The lead uses
`bash scripts/finish-work.sh work/<branch> <reviewed-full-sha>` after checks to land
on `main` and retire the branch. Keep any unmerged or advanced tip and report it.
Every `work/` branch is dated in its name and is closed by `finish-work.sh` or by
`scripts/retire-work.sh` once its claim is released; `scripts/check-work-branches.py`
is the gate for branches left open.
The claim ledger at `refs/claims/ledger` is append-only: never rewrite, force-push or delete it, and never edit its generated boards by hand. A claim does not authorize device or model work.

Records are work too. A QA note, an evidence record, a traceability map or an owner-ruling edit goes on a claimed `work/` branch and through check-in and independent review exactly like code; `main` is reached with `finish-work.sh`, never by a direct commit. The only direct writes to `main` are the cadence release steps in [the release procedure](docs/RELEASING.md): the release-record commit, the `--candidate` pass and the immutable tag. When a record serves no claimable partition, take it to the partition whose requirement it serves; if none fits, open a blocking note and report it rather than landing the change on `main` and reconciling afterwards.

## Process clarifications (2026-12-27, after the PROC-08..10 review)

All slices use `origin/main`. See [collaboration](openspec/COLLABORATION.md).
Do not reuse work branches or move existing claim handles. The protected claim ref
`refs/claims/ledger` (not a branch) is append-only coordination data, never a
development base.

Pre-push runs BOTH gates, in this order:
  bash scripts/check-local.sh && DEVGATE_ROOT="$PWD/.devgate" python3 -B scripts/rebuild.py -- bash scripts/run-aiggp-gates.sh
check-local owns the release cadence (O-REV-5: an over-limit batch is refused),
the floors and the fixtures; the suite owns the AIGGP gates. Run the wrapped form
from [Before every rebuild](#before-every-rebuild) so the live nvdriver and Rust
identities are established and re-verified around the whole sequence. One
checkout per session: never share a checkout with another session, and verify
every push by the ref's new sha. No writer, reviewer or lead ticks a task box;
the independent post-commit audit owns every tick.

## README and release cadence (2026-12-27)

The README is a standing deliverable, not a one-time write. Two rules:

1. **At every release cut** (the O-REV-5 cadence: when the window reaches its
   limit, the release closes it), update the README's status and
   reference-check lines to the measured state of that window — what ran, what
   failed, what is measured. The release note's README summary is mandatory
   (the alpha-releases requirement), and the cut and the README update land in
   the same commit. Before candidate validation, remove every older
   `## v0.1.0-alpha.N` section: only the latest record and the Release history
   pointer remain, and `scripts/check-release.py` rejects accumulated sections
   at HEAD and in candidate mode without rewriting historical tags. README and
   documentation-only updates also land from a short-lived work branch (no pull
   request required).
2. **At every measured milestone** (a contract execution, a device-cell result,
   a portfolio measurement), add a dated line to the README's status section
   before the milestone's evidence is cited anywhere else. Claims stay scoped:
   a reference-side number is a reference-side number; the README makes no
   speed or fit claim the engine has not measured itself.

## AI-first push and release workflow (2026-12-27)

This project is agent-operated end to end. An agent never parks a change at
"ready for a human to press go": the same session that writes and gates the
work also lands it. The default sequence, after the wrapped pre-push gates run:

1. **Land.** The lead commits (the only role that commits and pushes) and pushes
   to `main`; `origin/main` is the integration line, not a development base.
   Push by ref: `git push origin HEAD:main`. Verify by the ref's new sha
   (`git ls-remote origin main` equals the new HEAD), confirm ancestry
   (`git merge-base --is-ancestor <prev-main> <new-main>`), confirm no ignored
   private path entered the tree, and re-read the live `refs/claims/ledger` tip.
2. **Release on cadence, without asking.** `scripts/check-release.py` counts
   first-parent changes after the last tag. When an open window reaches the
   limit (O-REV-5), the agent finishes the README release record and cuts
   `v0.1.0-alpha.N` itself in the same commit (contiguous next tag, never
   moved or rewritten; per `docs/RELEASING.md`), then pushes main and the tag
   together and verifies both. `v0.1.0-alpha.19` (2026-12-27) is the worked
   example: policy, the fmt defect the wrapped gate caught, and the release
   record landed and tagged in one push; the gate then read `count=0`.
3. **Audit.** After every landed commit or release, exactly one independent
   Sonnet auditor (`rustilio-auditor`, model `claude-sonnet-5-5`) reviews the
   landed SHA, owns every task tick and audits the derived rebuilds and the
   ledger. The writer does not tick and never approves its own work.
4. **Only the named HOLDs wait on a human.** Device/driver windows, CI image
   builds and runner enrollment, and GitHub Release objects are authorized
   separately. They are recorded as `NOT_RUN` rows with named blockers, never
   a silent skip and never a reason to stop pushing. Everything else —
   commits, pushes, cadence tags, verification and the audit — is the agent's
   own job. Documentation and README-only updates follow the same verified
   branch cleanup, with no pull request required.

## Fix-commit verification (2026-12-27, PROC-11)

A fix commit's message is written only after the fix is verified ON DISK: write the file first, then every fix assertion re-reads the file from disk, then the message names what was read back. An in-memory assertion is not a verification.
