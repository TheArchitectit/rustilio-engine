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

> **Read this first.** The staged diagnostic first open at level 1 of the
> alternate driver's bring-up ladder **failed** in teardown and the ladder
> stopped there. The owner then directed the part to boot the alternate driver,
> and the production GSP path passed. All five validation gates the product
> matrix requires for the part now have measured results; the results are mixed
> and are recorded per gate below. Nothing here qualifies a device, a driver arm
> or a cell. The alternate driver (D-LI-07) is self-authorized for this window
> only and is not cleared.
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
| Boot-time driver policy | changed | the part now boots `nvidia_rs`; stock `nvidia` is blacklisted and its install is refused |
| Production GSP path, first open | **PASS** | the part opened in 1.8 s, with the full ga10x sequence and a clean booter-unload at close |
| `nvidia-smi` over the driver | **PASS** | reports the part, the driver release, the 13.5 user-mode version and 4096 MiB |
| Five validation gates | all five have recorded results; the declared-features gate is mixed | probe, init and shutdown; the CUDA chain; fault, reset and concurrency; declared device features (one pass, one refused capability, six `NOT_TESTED`); platform and subsystem variant |
| Card state after the window | bound, idle | the alternate driver owns the part; no userspace holder |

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

The first id names the chip generation, the second is the boot stage (1) and the
third is the size of the GSP image the driver loaded; these are firmware
bringup note ids copied from the boot log above, not commit ids. The open then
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

## 5. The production GSP path, after a restart

`measured`. The owner directed that the part be made to boot the alternate
driver rather than the stock one, and granted the restart for it. Three facts
had to hold before the boot could carry the alternate driver:

1. The boot policy. A modprobe configuration file blacklists the stock modules,
   installs them to a command that refuses, points the legacy character-major
   alias at the alternate driver, and passes the alternate driver its own
   options; a modules-load entry asks for the alternate module; and the built
   module is installed into the running kernel's updates directory.
2. The initramfs. The first restart did **not** work: the old image carried the
   stock module and loaded it at 2.2 s, before the root file system's policy
   existed, so the stock driver took the part and the alternate module that the
   boot policy loaded later could not claim it. The image was rebuilt and its
   contents read back to confirm the policy is inside it.
3. The policy holds after the restart. `modprobe` refuses the stock module, the
   alternate module is the only NVIDIA module loaded, and it owns the part.

`measured`, on the second restart:

```text
nvidia_rs <bdf>: Rust PCI/DMA preparation complete; runtime engines armed for first open
nvidia_rs: /dev/nvidia-rsctl protocol 2 (runtime_engines=1)
```

A single open of the part's control node, with the production GSP path and no
diagnostic level, then returned success in 1.8 s and logged the full sequence:
the BAR1 window mapped 1:1 over the video memory, the four runlists live, the
copy-engine scrubber active, the interrupt and firmware queues set up, and at
close the booter-unload reported its clean result with the window register
cleared.

`measured`. `nvidia-smi` then reported the part through the driver:

| Field | Value |
| --- | --- |
| Kernel module version | 620.85.02 |
| User-mode version | 13.5 |
| Memory | 4096 MiB |
| Idle power, temperature | 6 W, 42 °C |

The legacy device nodes are bound by a helper that the window ran by hand. The
boot-time service for those nodes is not installed, so a later restart returns
the part to the alternate driver with its own nodes only; a userspace tool that
opens the legacy names needs the helper run again first. That is recorded as the
state, not as a step taken.

## 6. Card state at the end of the window

`measured`. The part runs the alternate driver, claimed at boot, with a passing
production first open and a passing `nvidia-smi` read. The stock driver is
refused by policy. This is the opposite of the note's first state and is what
the owner asked for. The restore to the pre-window assignment remains available
by removing the configuration file and rebuilding the image; it is **deferred**
by the owner's direction to boot this driver, not performed and not attempted.
Decisions Section 11 and the envelope's C12 require a restore at the window's
end with a failed restore recorded as a finding; the deferral is recorded here
as the reconciliation of the end state with that requirement, and no restore
failure exists because no restore ran.

## 7. The five validation gates

All five have measured results: the first two on both paths, the last three on
the production path that was up when they ran. A run is recorded with its own
command and output; no gate result is inferred from a prerequisite.

| Gate | State |
| --- | --- |
| probe, init and shutdown | `PASS` for the production path, `FAIL` for the diagnostic level-1 path |
| CUDA context, memory copy, native cubin, sync, cleanup | `PASS` |
| fault, reset and concurrency | `PASS`; recovery is scoped to the faulting process |
| declared device features | mixed: `kernelopen` `PASS`, the codec capability refused, the rest `NOT_TESTED` with reasons |
| platform and subsystem variant | `PASS` for this board on this platform; the other subsystem variants not run |

### Probe, init and shutdown

`measured`. Two paths were probed on the same part. The production GSP path
opened and closed the part cleanly (Section 5): the open returned success in
1.8 s and the close logged the booter-unload result with the window register
cleared. The diagnostic level-1 path opened, ran the same forward sequence and
failed in teardown (Section 4). The gate is recorded per path, not as one
verdict.

### CUDA context, memory copy, native cubin, sync, cleanup

`measured`, two runs. Both start from the driver's legacy device node.

The first run creates a context and proves the transfer path with no kernel:
device name, compute capability, total memory, context creation, a one-mebibyte
allocation, host-to-device copy, device-to-host copy, a context synchronisation
and the comparison of the two buffers. Output:

```text
device=NVIDIA GeForce RTX 3050 Ti Laptop GPU cc=8.6 mem=3695MiB roundtrip=match
cleanup ok
```

The second run compiles a kernel at run time for the part's compute capability,
loads the resulting native cubin, launches it, synchronises, and reads results
back. Output:

```text
cubin 3112 bytes
modload rc=0
getfn rc=0
launch rc=0
sync rc=0
first=2.000000 last=2.000000
rc=0
```

The same kernel compiled and launched a second way, from an untyped
foreign-function binding, **crashed inside the driver library at the launch
call**. The crash was not a driver defect: a direct C launcher of the identical
program, cubin and arguments completed on the same driver minutes later, so the
crash is attributed to the binding. It is recorded here because a later report
that reproduces it should not file it as a driver fault without this control.

### Fault, reset and concurrency

`measured`, three phases in one program and one follow-up run. The program
builds a kernel that writes through address `0x1000` (an unmapped virtual page)
and a kernel that does a correct elementwise add.

1. **Fault.** The faulting kernel is launched and the context synchronised. The
   launch is accepted and the synchronisation returns the illegal-address
   status; the driver logged the fault with the faulting engine, channel and the
   exact fault address. The fault did not disturb the machine, and the process
   that owns the context was the only casualty:

   ```text
   fault sync=700 (CUDA_ERROR_ILLEGAL_ADDRESS)
   ```

   ```text
   NVRM: Xid (PCI:<bdf>): 31, ..., channel 0x00000009, intr 00000000. MMU Fault: ENGINE GRAPHICS GPC0 GPCCLIENT_T1_0 faulted @ 0x0_00001000. Fault is of type FAULT_PDE ACCESS_TYPE_VIRT_WRITE
   nvidia_rs: ga10x: GSP-RM: RC triggered (engine, chid, type, fault address) 1 9 1f 1000
   ```

2. **Reset.** Destroying the faulted context returned success, but every later
   context creation **in that process** returned the illegal-address status,
   including after a primary-context reset that itself reported success. A
   context created in a **new process** on the same device, with no device reset
   and no driver reload, then ran the correct kernel:

   ```text
   ctxdestroy rc=0 (CUDA_SUCCESS)
   fresh ctx rc=700 (CUDA_ERROR_ILLEGAL_ADDRESS)
   primary reset rc=0 (CUDA_SUCCESS)
   fresh ctx after reset rc=700 (CUDA_ERROR_ILLEGAL_ADDRESS)
   postfault-process launch=0 sync=0 first=6.000000
   ```

   So fault recovery is scoped to the faulting process: the context is poisoned
   for the process's lifetime and the device is healthy for a new process. This
   gate records the behaviour; it does not claim it matches the stock driver,
   which was not loaded on this host during the window.

3. **Concurrency.** Eight threads, each with its own context, each compiling the
   kernel, allocating on its own context, launching 256 threads, synchronising
   and checking every result value:

   ```text
   concurrency: 8 contexts, failures=0
   ```

### Declared device features

The board row declares eight features. A feature is recorded as measured only
when the window exercised it on the part through the driver; the rest carry the
reason they could not be exercised. Every `NOT_TESTED` row's owner is the gate
owner named in the authorization (Section 11 of the owner record) and its
expiry is the end of this window; none of them is a deferral granted beyond
it.

| Feature | State | Evidence or reason |
| --- | --- | --- |
| `kernelopen` | `PASS` | the part runs on the open GSP-RM path: the alternate driver bound it, completed a production first open and served the whole CUDA chain |
| `gsp_proprietary_supported` | `NOT_TESTED` | needs the proprietary kernel flavor, which the boot policy refuses on this host; the GSP-RM path itself is exercised above, but the proprietary module is not |
| `runtimepm` | `NOT_TESTED` | no power-state transition was attempted; the device was held active (`power/control` `on`) for the whole window and idles at 3–6 W |
| `dpycbcr420`, `dpgsynccompatible`, `hdmi4k60rgb444`, `hdmigsynccompatible` | `NOT_TESTED` | display features with no display attached (`Display Attached: No`); the drive of an output would need a display and is outside this window |
| `vdpaufeaturesetK` | `NOT_TESTED`, codec path refused | VDPAU needs an X display, so the API itself was not exercised; the hardware capability behind it was probed through the codec engines and the capability query was refused by the driver (below) |

The codec probe is a measured negative, and a precise one. The software stack
opens an encode session, the driver's route answers the capability query with
`NV_ERR_NOT_SUPPORTED`, and the session open fails:

```text
[h264_nvenc] OpenEncodeSessionEx failed: unsupported device (2)
```

```text
nvidia_rs: rt ...[2174] RM_CONTROL cmd=0x801b01 status=0x5b size=16
```

`0x801b01` is `NV0080_CTRL_CMD_NVENC_GET_CAPS` (`src/nvidia/src/gpu/gsp_pointer_controls.rs`)
and `0x5b` is `NV_ERR_NOT_SUPPORTED`. The decode direction could not be measured:
the codec library's own device query reports no device on this host while the
same device serves contexts and launches, so the decode probe is attributed to
the harness and stays `NOT_TESTED` rather than counted against the driver.

### Platform and subsystem variant

`measured`, one board on one platform. The part reports a subsystem pair
(reproduced here only as `<subsystem>`).
The driver bound it through the part's PCI modalias, on a hybrid platform where
the integrated GPU drives the display and the part is a secondary, display-less
device. On that configuration the part passed every other gate in this note, so
the features that were exercised were reached on this platform exactly as
recorded above; the unexercised features stay `NOT_TESTED` on every platform
available to the window.

The matrix lists specific rows for other OEM subsystems of the same device and a
wildcard row for the rest; this subsystem is covered by the wildcard, and the
specific rows are different boards that were not available to this window. No
subsystem row is edited, no other variant was run, and this gate claims nothing
about the boards it could not test.

## 8. Where this goes upstream

`measured` facts only. The alternate driver's repository carries, per board, a
list of five required validation gates. This window is evidence for all five on
the part's own board row: two probe paths, the CUDA chain, fault and
concurrency, each declared feature per the table above, and the one platform
and subsystem available. Nothing is written to any row by this note.

### The field report submitted upstream

The window's evidence was written up as a field report and opened against the
alternate driver's repository as pull request **nvdriver/nvdriver#4568**
(`https://github.com/nvdriver/nvdriver/pull/4568`), titled *field report for the
RTX 3050 Ti Laptop GPU on the production GSP path*. It is a documentation pull
request: one file under `docs/`, no code, no table or matrix row edited, no
commit identity, branch name or snapshot of the alternate driver carried into
this repository. `inspected`: the pull request is open and mergeable, with no checks
configured on that path at the time of writing.

The report's sections, and what each records:

1. **Environment** — the part, the subsystem, the installed userspace release,
   the host kernel, the bootloader and the module build; every host identifier
   redacted.
2. **Boot policy** — the exact configuration that makes the part boot the
   alternate module (blacklists, refused installs, character-major alias and the
   module's own options) and the initramfs finding: a rebuild that carries the
   policy inside the boot image is what makes it hold, because the stock module
   in the old image loads first.
3. **Production GSP path** — the first open in 1.8 s with the full ga10x
   sequence quoted from the log, and `nvidia-smi` reporting the part through the
   driver.
4. **CUDA** — the two runs this note records in Section 7, plus the control note
   that an untyped foreign-function binding crashed at the launch call where a
   direct C launcher of the identical program did not, so the crash is not filed
   against the driver.
5. **The diagnostic level-1 defect** — the teardown failure this note records in
   Section 4, with the code path that produces `stage=91` and the meaning of the
   `EIO` the open returns, and the boot-pack build control that excludes a
   pack/release mismatch.
6. **Fault, reset and concurrency** — the contained fault with its Xid line and
   the process-scoped recovery, and the eight concurrent contexts.
7. **The refused codec capability** — the `NV0080_CTRL_CMD_NVENC_GET_CAPS`
   answer, with the control id and status quoted and the source file that names
   it, recorded as a precise negative.
8. **Not tested** — the declared features and variants the window could not
   exercise, each with its reason.
9. **Product-matrix note** — which of the five gates the evidence covers and the
   statement that no row is edited by the report.

The report was submitted in two steps: the initial report, then an update that
added the fault, codec and not-tested sections measured after the first
submission, with the pull request's description refreshed in the same pass. `inspected`: both
tips were verified against the remote reference after pushing; the commit
identities and the branch are recorded only in the private window record, per
the repository's rule that no alternate-driver commit, branch or snapshot lives
in this tree.

What the pull request does not claim, matching this note: no row status change,
no gate tick, no parity statement against the stock driver (which was not
loaded on the host during the window), no throughput or quality result, and no
supportability statement beyond the measured slices it quotes.

## What this note does not claim

- No `PASS` for the driver arm as a whole, and no gate result beyond the ones
  recorded per gate above.
- No device identity fact beyond what the driver and the runtime report.
- No measurement, throughput, latency, fit, capacity or quality result.
- No change to the self-authorized status of the alternate driver and no change to any cell row.
