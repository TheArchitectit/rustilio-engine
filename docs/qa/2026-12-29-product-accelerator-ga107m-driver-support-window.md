# GA107M driver-support window — first open at diagnostic level 1

**Date:** 2026-12-29 (all times in this note are UTC)
**Engine head:** `3a0aa26bea038a79fbf9a2c193c9ee10b95c574f` (the head this note is
added on)
**Cell class:** the GA107M early-testing cell of O-REV-11, opened bare-metal for
this window with its display on the integrated GPU
**Sprint:** P5.1a (`openspec/changes/product-accelerator`)
**Authorization:** owner record, `openspec/changes/product-evidence/decisions.md`
Section 11 (bare-metal early-testing lane for GA107M driver support, this window
only)
**Purpose:** the five validation gates the product matrix requires for the part,
and their observed results

> **Read this first.** This note records one staged diagnostic first open at
> level 1 of the alternate driver's bring-up ladder. It qualifies no device, no
> driver arm and no cell. The open **failed**. None of the five validation gates
> ran, so all five are `NOT_RUN`. The HOLD on the alternate driver (D-LI-07) is
> lifted for this window only and is not cleared.
>
> Sanitized tracked record. No host name, user name, personal path, address,
> serial, UUID, PCI address or hardware topology is reproduced here. The
> alternate-driver commit identities are quoted only in the private window
> record, which is where the repository rule keeps them.

## Outcome in one table

| Item | State | One-line reason |
| --- | --- | --- |
| Checklist C5 (source identity) | `PASS` | the clean clone is at the live upstream commit and carries no untracked or ignored path |
| Module built at that commit | `PASS` | `make modules` exit 0; the kernel-module gate reported `passed: true` |
| Card claimed by the alternate driver | `PASS` | the driver bound the part and logged its PCI/DMA preparation line |
| Diagnostic level 1, forward path | reached | the three GSP-RM boot milestones logged (stage 3 = boot complete) |
| Diagnostic level 1, teardown | **FAIL** | the SEC2 booter unload timed out; the open returned `EIO` (5) |
| Level 2 and above | not attempted | a timeout is a stop signal; the ladder does not advance past a failed level |
| Five validation gates | `NOT_RUN` (5 of 5) | the first open must pass before any gate runs |
| Card state after the window | unbound, idle | no driver holds the part |

## 1. Inputs the window needed and how each was met

| Input | State | Evidence |
| --- | --- | --- |
| Clean alternate-driver clone at the live upstream commit | `PASS` | the read-only identity check reported the clone clean and advanced from an older local tip to the live one |
| A kernel module built from that commit | `PASS` | built in the clone; the module gate reported `passed: true` with the largest stack frame and IBT checks in place |
| The part free of any other driver | `PASS` | released from the VFIO driver and the driver-override cleared before the bind |
| GSP image and boot ucode of the driver's release | `PASS` | both images are installed for the driver release the module reports |
| A GA102-family boot pack | built twice, `inspected` | see Section 3 |

## 2. First open at level 1, without a boot pack

`measured`. Load with the level-1 diagnostic parameters, then open the part's
own control node once; the open runs the stage.

The three GSP-RM boot notes the driver logged:

```text
bringup note 47530002 00000004
bringup note 47530001 00000001
bringup note 47530003 01171898
```

`47530002` names the chip generation, `47530001` is the boot stage (1) and
`47530003` is the size of the GSP image the driver loaded. The open then
searched its boot-pack paths: the two direct loads that were tried first failed
with `ENOENT`, and the compressed variants and the last fallback failed with the
error the open returned, **errno 40**, not the documented success value.

The card was unbound and the module unloaded cleanly afterwards.

## 3. The boot pack

`measured`. The tree's extractor builds the pack from the four generated
bindata tables of an NVIDIA open-source driver release. It was run against two
releases of the same driver family:

| Source release | Sections | Pack bytes | Payload digest | Pack digest |
| --- | --- | --- | --- | --- |
| earlier release | same | 259 216 | `81cfae1f…` | `ba0e0e3d…` |
| the release the module reports | same | 259 216 | `81cfae1f…` | `ba0e0e3d…` |

The two packs are byte-identical. **The pack was never mismatched against the
installed release**, so a pack mismatch is excluded as the cause of anything
below. The pack was installed at the documented path and the driver loaded it
on the next open without a firmware error.

## 4. First open at level 1, with the boot pack

`measured`. Same parameters, same single open. The forward path now completed:
the boot-stage note reached **3**, and the driver logged its firmware-status
note between the milestones. The teardown then ran, and the SEC2 booter unload
returned:

```text
nvidia_rs: gsp stage=91 a=0x80000065 b=0x0
quarantined DMA context retaining 17 allocations; DMA quiesced, releasing PCI lease
```

`inspected` in the module's source: stage 91 is emitted only from the teardown
path, at the SEC2 booter unload, and `0x80000065` is that call's timeout status
(the high bit marks an error, the low status is the firmware queue timeout).
The open returned **errno 5** (`EIO`).

The source also says what that `EIO` means, and it is not the forward boot: the
diagnostic path returns the forward result combined with one condition — whether
teardown released its DMA. A teardown that cannot confirm quiescence returns
`EIO` even when the forward boot succeeded (`diagnostic_boot_result`,
`src/nvidia/kernel/gsp_bringup.rs`). The boot milestones above are the evidence
that the forward path completed.

What this establishes, and what it does not:

- `measured` — the forward boot of the forward path reached its final
  milestone before teardown began.
- `measured` — the failing call is the SEC2 booter unload, not the boot.
- `inspected` — the same teardown function that logged stage 91 records an
  unconfirmed unload and keeps the module pinned rather than discarding the
  possibility that the engine is still running. The module's reference count
  stayed at four and the unload was refused afterwards; a host reboot is the
  documented clear. No agent ran a reboot.
- `inferred`, not claimed — why the unload does not complete on this part. The
  pack is excluded (Section 3). Nothing in this window distinguishes a timing
  budget, a state the level-1 forward path leaves SEC2 in, or a part-specific
  behaviour.

A timeout is a stop signal. Level 2 was not attempted, no parameter was retried
under a second setting, and no firmware image was swapped to make the stage
pass.

One more code fact bounds what a higher level would have added: on this path the
level argument is accepted and not used, and the diagnostic sequence is the same
for every level below the one the path refuses. A later level would have
repeated this sequence, not extended it.

## 5. Card state at the end of the window

`measured`. The part is unbound from every driver and idle. The module that
ran the open remains loaded and pinned by the unconfirmed unload, so the
alternate driver's own unload is refused until the host is restarted. The
restore to the pre-window driver assignment has **not** happened and is
recorded here as pending, with the reason. Running no reboot, shutdown or power
action is part of this window's authorization.

## 6. The five validation gates

`NOT_RUN`, all five. The first open must pass before any of them runs, and it
failed at level 1. No gate was run to make a row pass.

| Gate | State |
| --- | --- |
| probe, init and shutdown | `NOT_RUN` |
| CUDA context, memory copy, native cubin, sync, cleanup | `NOT_RUN` |
| fault, reset and concurrency | `NOT_RUN` |
| declared device features | `NOT_RUN` |
| platform and subsystem variant | `NOT_RUN` |

## What this note does not claim

- No `PASS` for the alternate driver or any validation gate.
- No device identity fact beyond the driver's own bind.
- No measurement, throughput, latency, fit, capacity or quality result.
- No change to the HOLD on the alternate driver and no change to any cell row.
