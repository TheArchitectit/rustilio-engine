# Sprint 03 — VFIO nvdriver experiment (H1)

**Goal:** test H1 — nvdriver on a disposable VFIO guest runs the engine's
`check-cuda` to `CUDA parity PASS`.
**Owner:** hardware operator + independent reviewer.
**Depends on:** Sprint 02 green.
**State:** BLOCKED on Sprint 02.

## Hypothesis

On a disposable VFIO guest on the target Pascal card, nvdriver `1980a84` built
for the guest kernel, loaded with `runtime_engines=1`, `pci_target=<bdf>`,
`driver_version=<installed 580>`, `uvm_sysfs_compat=1`, after a stock warm
handoff, runs `check-cuda 0` to exit 0 with `CUDA parity PASS`.

## Preconditions

- Sprint 02 evidence in hand; the guest can reproduce the stock pass.
- The 580.178.04 pre-GSP firmware (`gp10x.fw`) fetched and SHA-256 verified.
  It is not on the development host; do not silently substitute 580.196.11.
- nvdriver `1980a84` built for the guest kernel. `BUILD_BRIDGES=0` is required
  when `CONFIG_MODVERSIONS` is unset (as on the host distribution [host-kernel]).
- A snapshot or fresh VM you can discard. Never run this on the host desktop.
- No `.devgate/` or CI-wiring file is needed: the only engine command here is
  `cargo run` from the branch tree.

## Steps

1. Confirm the device is isolated:

   ```sh
   lspci -Dnns | grep -i nvidia
   readlink -f /sys/bus/pci/devices/<bdf>/iommu_group
   ```

2. Build and identify the module:

   ```sh
   make modules BUILD_BRIDGES=0
   sha256sum nvidia_rs.ko
   modinfo ./nvidia_rs.ko | grep -E 'version|srcversion'
   ```

3. Stage and verify the firmware. `tools/extract_gv100_firmware.py` ships in
   the nvdriver checkout, not this repo; run it there:

   ```sh
   # from the nvdriver checkout
   python3 tools/extract_gv100_firmware.py --family gp10x
   sha256sum gp10x.fw
   install -D gp10x.fw /lib/firmware/nvidia-rs/580.178.04/gp10x.fw
   ```

4. Warm handoff: let the stock 580 userspace initialise the card, then load the
   module with the parameters above. Confirm:

   ```sh
   cat /sys/module/nvidia/initstate
   cat /sys/module/nvidia_uvm/initstate
   nvidia-smi -L
   ```

5. Run the gate, once asserting the driver and once letting `auto` observe it:

   ```sh
   RUSTILIO_CUDA_DRIVER=nvdriver cargo run --locked --release --features cuda -- check-cuda 0 \
     2>&1 | tee /tmp/nvdriver-h1.log
   echo "rc=${PIPESTATUS[0]}" | tee -a /tmp/nvdriver-h1.log
   ```

6. Capture, before unloading: full `dmesg`, RM/UVM statuses on any failure,
   `nvidia-smi -q`, hwmon, `modinfo`, module parameters, stdout/stderr, exit
   status.

7. Unload and restore; verify no Oops/Xid/DMAR; reboot fresh and confirm the
   stock driver returns.

8. Write `docs/qa/<YYYY-MM-DD>-nvdriver-vfio-<gpu>.md` with the result. A pass
   must include the parity line and exit 0; a fail must name the boundary
   (context 999, RM status, launch/sync error, delta, or hang).

## Acceptance

- Pass: `CUDA parity PASS`, exit 0, clean unload, second run reproduces.
- Fail: a documented boundary. Both outcomes are results; do not patch to force
  a pass.
- No claim beyond the tested cell.

## Stop conditions

- Hang, Oops, Xid, DMAR, or non-zero RM status on context/alloc/module/launch:
  power-cycle the guest (never the host), record the signature, stop.
- Missing firmware or build failure: record `NOT_RUN` with the blocker; do not
  install stock packages or change the host.

## Handoff

If H1 passes, Sprint 04 may provision the lane on a dedicated host or VM. If it
fails, close the Pascal track on this hardware until upstream publishes a
master-based GP102/GP104 CUDA result; record the decision.
