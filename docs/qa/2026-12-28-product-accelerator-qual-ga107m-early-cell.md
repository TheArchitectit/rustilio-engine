# GA107M early-testing cell — P5.1a qualification-cell record

**Date:** 2026-12-28 (all times in this note are UTC)
**Engine head:** `c965baf64702b68f05d8232af3e7b3c2276bc700` (the head the note was opened at; later edits of this note land on later heads)
**Cell class:** the GA107M early-testing cell of O-REV-11 (a 4 GiB laptop GPU run
inside the disposable single-GPU guest)
**Sprint:** P5.1a, tasks 1.1 to 1.5 (`openspec/changes/product-accelerator`)
**Authorization:** owner record, `openspec/changes/product-evidence/decisions.md`
Section 10 (one supervised window for the device facts of P5.1a)

> **Read this first.** This is the **early-testing cell**, not the 16 GiB Ada
> product-qualification cell. The **stock driver arm is `NOT_RUN`** in this
> window. Any device fact this window could have produced would have been an
> **alternate-driver fact**: the cell's GPU is assigned to the disposable guest
> and the guest runs the alternate kernel driver. **Nothing in this note
> qualifies the Ada cell, the stock driver arm or the alternate driver arm.**
> The alternate driver (D-LI-07) is a separate self-authorized track.
>
> Sanitized tracked record. No host name, user name, personal path, address,
> serial, UUID, PCI address or hardware topology is reproduced here. Those
> values, when they exist, are in the private window record that belongs to
> this note.

## Outcome in one table

| Task | State | One-line reason |
| --- | --- | --- |
| 1.1 Safety approval | recorded | cell, window, supervision and two owner waivers recorded; watchdog rechecked active |
| 1.2 Device identity | `NOT_RUN` | no device step ran in this window |
| 1.3 Revision and commands | recorded; device execution: **none** | head recorded; the commands that ran were offline and none opened a device. The alternate-driver source state the window found is recorded under "Why the device steps did not run" |
| 1.4 Stock fixture gate | `NOT_RUN` | stock arm not run in this window; device steps stopped at window start |
| 1.5 This note | written | labels applied to every value |

No guest was booted in this window. No device was opened. No model was read,
loaded or started. No driver was built, loaded, unloaded or reset.

## 1.1 Safety approval

| Item | State | Evidence |
| --- | --- | --- |
| Cell | recorded | the early-testing cell of O-REV-11, named for this window by the owner record (Section 10.1). The Ada cell of D-LI-05 is not available and is not substituted. |
| Window | recorded | the device steps of partition PT-0014 on 2026-12-28. The entry expires when those steps end and transfers to no later window. |
| Supervision and power-cycle authority | recorded (owner-stated) | a person is physically present at the cell and holds the power-cycle authority; agents act under that supervision and run no reboot, shutdown or power action. This is taken from the owner record and was not inspected by the writer. |
| Watchdog | `inspected` — active | the runtime watchdog service was read again at the start of the window: active, its main process holds the watchdog device. |
| Restart alerts | **waived by the owner, this window only** | recorded as waived, never as passing. No alert control was built, found or verified. |
| Independent power recovery | **waived by the owner, this window only** | recorded as waived, never as passing. No recovery control was built, found or verified. |
| Single-GPU VFIO-only disposable guest | `inspected` | on the host at window start the cell's GPU was bound to the VFIO driver and was alone in its IOMMU group. No guest was running. |
| Pre-GPU checklist (safety envelope Section 3) | not satisfied | line C5 (source identity) did not hold at window start. The envelope stops the device step on a missing line, and the step was stopped. The row-by-row record is in the private window record. |

## 1.2 Device identity

Every field of requirement product-accelerator-15 is `NOT_RUN` in this window
and none is defaulted.

| Field | Value | Label | Blocker |
| --- | --- | --- | --- |
| Device ordinal | not read | `NOT_RUN` | device steps did not run |
| Device name | not read | `NOT_RUN` | device steps did not run |
| Compute capability | not read | `NOT_RUN` | device steps did not run |
| UUID | not read | `NOT_RUN` | device steps did not run |
| PCI address | not read | `NOT_RUN` | device steps did not run |
| Driver version | not read | `NOT_RUN` | device steps did not run |
| Driver kind | not read | `NOT_RUN` | device steps did not run |
| Runtime version | not read | `NOT_RUN` | device steps did not run; the engine reads no runtime version (`drv-sel-04`) |
| Toolkit version | not read | `NOT_RUN` | device steps did not run |
| NVRTC version | not read | `NOT_RUN` | device steps did not run |

The blocker for every row is the same and is named once: **the device steps
were stopped before any guest boot because checklist line C5 did not hold at
window start** (Section "Why the device steps did not run").

The name, compute capability and memory size this cell reported under the
stock driver on 2026-12-27 are in
`docs/qa/2026-12-27-ga107m-early-cell.md`. That is an earlier window on the
stock arm. It is not restated here as a value of this window and is not an
alternate-driver fact.

## 1.3 Revision, commands, exit statuses, device execution

Engine head: `c965baf64702b68f05d8232af3e7b3c2276bc700` (`inspected`).

Commands that ran for this window, in sanitized form:

| Command | Exit status | What it is |
| --- | --- | --- |
| `python3 -I <copy of scripts/check-nvdriver.py at this head> --source <clean clone> --verify-only` | 1 | the source identity check, read-only: it queries the live ref and changes nothing. It refused the clone as not clean (one stray ignored path). |
| `git ls-remote --symref <canonical alternate-driver repository> HEAD` | 0 | a ref query; it returned ref names only and transferred no object. |
| host state reads (binding, IOMMU group membership, unit states, guest process count, power supply) | 0 | read-only; no device was opened |

A byte-identical copy of `scripts/check-nvdriver.py` was used because the
engine checkout is not on the cell. The script is standard-library Python.

**Device execution: none.** Guest boots: 0. No kernel ran on the GPU, no device
query was issued and no engine binary was started in this window.

## 1.4 Stock fixture gate

**`NOT_RUN`.**

| Field | Value |
| --- | --- |
| Gate | stock fixture gate (`check-cuda` under the stock driver) |
| Result | `NOT_RUN` |
| Blocker | 1. The stock driver arm is not run in this window (owner value, decisions Section 10.1), so no guest of this window carries the stock driver, and a fixture run in this guest would be an alternate-driver result, not the stock fixture gate. 2. The device steps were stopped at window start because checklist line C5 did not hold. |
| Owner role | `accelerator writer` (the role the gate registry supplies for this gate) |
| Expiry | `BLOCKED: architect input (see evidence-governance-addenda)` |

The stop rule of this task held: no model step followed a `NOT_RUN` fixture.
No fixture was run to make this row pass, and the row is not retried.

## 1.5 This note

Written under `docs/qa/` with `inspected`, `measured`, `inferred` and
`NOT_RUN` labels on every value. This note changes no source, test, spec,
threshold or registry file, and it ticks no task box.

## Why the device steps did not run

The safety envelope requires every checklist line to hold before any device
step, and it stops the step on a missing line. At window start:

- **C5 (source identity) did not hold.** The read-only identity check refused
  the clean alternate-driver clone. Its full output line:

  ```text
  FAIL: source is not clean (1 path(s)); commit or remove them first
  ```

  The findings, as read:
  - **Stray path (`inspected`).** The clone carries one ignored path,
    `tools/__pycache__/`, with one bytecode cache file in it. The file's
    modification time is earlier than this window. An ordinary
    `git status --short` shows nothing; the ignored path appears only with
    `--ignored=matching`.
  - **Stale tip (`inspected`).** The clone's tip is not the live upstream tip.
    A ref query returned a different commit. Both commit identities are quoted
    only in the private window record; neither is pinned here.
  - **Not curable in this window.** Removing the stray path changes a clone
    that is not this partition's, and a refresh transfers objects, which this
    window does not do. The writer removed nothing and refreshed nothing.
- **The only built module is from an earlier commit (`inferred`).** Of the
  alternate-driver clones on the host, one holds a built module. That clone's
  head is neither the clean clone's tip nor the live upstream tip, and the
  clone lists build and report files as changes. The commit is inferred: it is
  the clone's head, and the earlier guest run's report records the same head
  with the same module hash. The module does not carry its source commit.
  The runner refuses a missing module and this window does not build one, so a
  guest boot in this window would have loaded this module.
- **C4, C6 (fixture part), C7 and C8 did not hold either.** C4 and the fixture
  part of C6 are `NOT_RUN` because the stock arm is not run in this window, as
  the owner decided. C7 and C8 are `NOT_RUN` because nothing in this window
  exercised a refusal path or compared a device result.

The alternate-driver commit identity is live. It is quoted only in the private
window record and is not pinned here.

## What a later attempt would need

Facts about the state this window found, not steps taken or planned:

| Needed for a later attempt | State in this window | Owner role | Expiry |
| --- | --- | --- | --- |
| The clean clone without the stray path, and brought to the live upstream commit | not done; the owner has not authorized it for this window | `BLOCKED: architect input (see evidence-governance-addenda)` | `BLOCKED: architect input (see evidence-governance-addenda)` |
| An alternate-driver module built at that commit, so that a guest loads a module from the current source | not done; the owner has not authorized it for this window. The only built module is from an earlier commit | `BLOCKED: architect input (see evidence-governance-addenda)` | `BLOCKED: architect input (see evidence-governance-addenda)` |

Two further facts hold for any later attempt on this cell, and neither is a
step:

- The runtime watchdog service is a transient unit. It was read again at the
  start of this window and would be read again at the start of a later one.
- The owner's values are recorded per window. The two waivers of this window
  do not carry over to a later one.

## What this note does not claim

- No qualification of any cell, and no `PASS` for either driver arm.
- No device fact. Every device field is `NOT_RUN`.
- No measurement, throughput, latency, fit, capacity or quality result.
- No change to the self-authorized status of the alternate driver and no change to any Ada cell
  row.
