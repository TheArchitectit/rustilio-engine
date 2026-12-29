# Device-run methods: bare metal and the disposable guest

**Status:** recorded 2026-12-29 under owner record Section 13 of
[decisions.md](decisions.md). Bare metal is the current lane; the disposable
guest is kept as a recorded alternative because a future feature set may need
one of these methods, or a container variant of the guest method. This note
documents both so neither has to be rediscovered.

Sanitized. No host name, user name, personal path, address or serial is
reproduced; device paths are the standard PCI function path.

## What both methods have in common

- One GPU, the pre-provisioned patched driver, no driver install inside the
  run, and the engine binary plus its runtime library staged together.
- The engine is the same release build: `--features cuda,local-chat-api`, with
  `check-cuda 0` passing its parity gate
  (`CUDA parity PASS (atol=0.00001, rtol=0.00001)`) before `serve-qwen35`
  starts.
- The model artifact and tokenizer are the pinned pair; the server line is
  `serve-qwen35 <artifact> <tokenizer> <port> <context> <gpu ordinal>`.
- The counter and plan lines on the server stream are the run's evidence; a run
  with no placement plan before the backend and no residency line after a
  request is recorded as a failed run, not retried into green.

## Method A: bare metal (current lane)

The engine runs as an ordinary process on the machine that owns the GPU, with
the display on the integrated GPU.

**Preconditions.** The patched driver has claimed the part: `nvidia-smi` names
the device, `/dev/nvidia0` and `/dev/nvidiactl` answer, and the device symlink
under `/sys/bus/pci/devices/0000:01:00.0/driver` points at the patched driver.
The LLM stack is off, no model-server port is bound, and a device thread in
`D` state stops the run.

**Procedure.**

1. Confirm the driver binding and `nvidia-smi`; record the identity.
2. Export the runtime library and library path, then run
   `rustilio-engine check-cuda 0` and require the parity PASS line.
3. Start `serve-qwen35` in the background, wait for
   `Qwen3.8 CUDA chat ready: http://127.0.0.1:<port>/v1/chat/completions`,
   and keep the server log as the evidence stream.
4. Send the requests; the plan line appears once at start and a residency line
   follows each request.
5. Stop the server; the GPU stays bound to the patched driver.

**Failure mode observed 2026-12-29 (inferred).** A GPU that the guest ran is
left initialized by the guest's driver. After the guest exits, the host driver
probe refuses the part (`No such device` from the driver bind) even though PCI
config space and BARs read correctly, and the device stays unbound. A driver
module reload and a bus rescan do not clear it. The lane therefore assumes the
GPU is in host state — the state it has at boot. Recovering it needs the
owner's power cycle; the sysfs/`setpci` reset path is forbidden and is not a
recovery option. Consequence: the two methods are exclusive on one boot. A
bare-metal run follows a power cycle, not a guest run.

## Method B: disposable guest (recorded alternative)

The engine runs inside an isolated minimal guest with one assigned GPU passed
through to it. The image carries the staged engine, model, tokenizer and
runtime library under one directory; the image root is the guest home.

**Preconditions.** The GPU is bound to the passthrough driver for the run; the
runner assigns exactly one GPU, leaves the boot ROM bar off, and boots the
minimal image with the engine's directory on an extra block file.

**Procedure.**

1. Build and stage the engine binary against the image layout (mount the image
   writable, replace the binary, sync, unmount) and record its SHA-256.
2. Boot the runner with the image and the run script; the script brings up
   loopback, checks for a `D`-state device thread, runs `check-cuda`, then
   `serve-qwen35`, and sends the requests from inside the guest.
3. Collect the serial log; the plan, residency and request lines are the
   evidence.
4. On exit the runner returns the GPU; a non-passing final state is recorded
   as the run's result.

**What the guest costs.** The engine's wall clock includes the emulated
machine's CPU path for every non-matvec operator; the observed per-token times
in the early cell reflect that and are not a hardware read.

## A container variant (future only)

A container of method A would replace the guest with a process sandbox around
the same staged directory and the same driver binding; it needs device nodes,
the runtime library and the artifact mounted, and it shares the bare-metal
preconditions. It is explicitly future work and nothing is built toward it.

## Where each method is recorded

| Method | Record |
| --- | --- |
| Bare metal | owner record Section 13 of [decisions.md](decisions.md); C3 of the [safety envelope](safety-envelope.md) |
| Disposable guest | this note's Method B, and the pre-Section-13 C3 text in git history; Section 11 amends the VFIO line for one window and does not copy the guest method |
