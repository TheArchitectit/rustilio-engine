# Sprint 03 — VFIO nvdriver experiment (H1)

**Goal:** test H1 — nvdriver on a disposable VFIO guest runs the engine's
`check-cuda` to `CUDA parity PASS`.
**Owner:** hardware operator + independent reviewer.
**Depends on:** GPU plan G1 PASS (the current compatibility gate), Sprint 02
green, and the separate alternate-driver contract approval, which is currently
absent.
**State:** BLOCKED on G1 PASS, Sprint 02 PASS, and that unapproved contract.
This brief is a historic outline with preconditions; it contains no command to
run now. Nothing here is physically executable in this state.

## Hypothesis

H1 is a hypothesis, not a result: untested, and not green until a recorded pass
exists. On a disposable VFIO guest on the target Pascal card, the nvdriver HEAD
recorded at sprint start (historical note: `1980a84` is what the research read
then, not a required commit) built for the guest kernel, loaded with the
parameters that HEAD documents, after a stock warm handoff, runs `check-cuda 0`
to exit 0 with `CUDA parity PASS`. The historical hypothesis used
`runtime_engines=1`, `pci_target=<bdf>`, `driver_version=<installed 580>` and
`uvm_sysfs_compat=1` at that reference; those are the research's values, not
required settings. The warm handoff is a precondition to attempt, not a
guaranteed starting state.

## Preconditions

- GPU plan G1 PASS recorded (the current compatibility gate) and Sprint 02
  evidence in hand; the guest can reproduce the stock pass.
- The separate alternate-driver contract approval recorded. It is currently
  absent; without it the experiment may not open.
- A recorded compatibility inventory of the guest kernel, module version and
  stock userspace before the warm handoff. A successful stock warm handoff is
  not presumed; the inventory is what lets a failure be read as new.
- The 580.178.04 pre-GSP firmware (`gp10x.fw`) fetched and SHA-256 verified.
  It is not on the development host; do not silently substitute 580.196.11.
- The nvdriver tip recorded at sprint start (refresh and record the run-start
  SHA separately from the static engine base) and built for the guest kernel
  using that HEAD's own build documentation. The research's historical reference
  needed a particular build-bridge setting when kernel module versioning was
  unset; that is history, not a setting to copy. Confirm any current requirement
  from the recorded HEAD's own documentation.
- A snapshot or fresh VM you can discard. Never run this on the host desktop.
- No `.devgate/` or CI-wiring file is needed: the only engine command here is
  `cargo run` from the branch tree.

## Steps (historic outline — blocked, nothing to run now)

No command below is executable in the current state. Each step records what an
authorised future window would do; the procedure is derived from the recorded
HEAD's own documentation at that time, not from this brief.

1. Confirm the device is isolated in its IOMMU group and no stock module owns
   the card. Record the observed group and owning modules as inventory.
2. Build and identify the module following the recorded HEAD's own build
   documentation. No build command or flag is fixed here because the requirement
   moves with upstream. Record `sha256sum` and the `modinfo` fields the build
   emits; record `srcversion` only if the build emits one, and never treat it as
   authoritative across builds.
3. Stage and SHA-256 verify the 580.178.04 `gp10x.fw` using the recorded HEAD's
   documented procedure. The extractor lives in the nvdriver checkout, not this
   repo. Record the hash before any warm handoff.
4. Attempt the warm handoff: let the stock 580 userspace initialise the card,
   then load the module with the parameters the recorded HEAD documents. If the
   stock userspace does not initialise the card, record the compatibility
   inventory and stop; do not assume the guest recovers. The initstate files and
   the device list are captured as evidence, not asserted in advance.
5. Run the engine gate through the recorded procedure, once with the driver
   asserted and once letting `auto` observe it; capture stdout, stderr and the
   real exit status.
6. Capture, before unloading: full `dmesg`, RM/UVM statuses on any failure,
   `nvidia-smi -q`, hwmon, `modinfo`, module parameters, stdout/stderr, exit
   status.
7. Unload and record state; verify no Oops/Xid/DMAR. Whether or how to reboot
   or restore the guest is the recorded recovery authority's call, not a step in
   this runbook.
8. Write `docs/qa/<YYYY-MM-DD>-nvdriver-vfio-<gpu>.md` with the result. A pass
   must include the parity line and exit 0; a fail must name the boundary
   (context 999, RM status, launch/sync error, delta, or hang). A fail is FAIL,
   never a pass at a boundary.

## Acceptance

- Pass: `CUDA parity PASS`, exit 0, clean unload, second run reproduces.
- Fail: a documented boundary. A documented boundary is FAIL, never green; it is
  a recorded result, not a pass. Do not patch to force a pass.
- No claim beyond the tested cell.

## Stop conditions

- Hang, Oops, Xid, DMAR, or non-zero RM status on context/alloc/module/launch:
  preserve the evidence (logs, `dmesg`, RM/UVM state), stop, and return control
  to the recorded recovery authority. This runbook sets no power-cycle or
  restart step.
- Missing firmware or build failure: record `NOT_RUN` with the blocker; do not
  install stock packages or change the host.

## Handoff

If H1 passes, Sprint 04 may provision the lane in an isolated single-GPU VFIO
guest on approved dedicated hardware. If it fails, close the Pascal track on
this hardware until upstream publishes a master-based GP102/GP104 CUDA result;
record the decision.
