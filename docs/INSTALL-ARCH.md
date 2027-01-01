# Arch and CachyOS installation

This runbook covers a local, explicit-CUDA RUSTILIO installation on Arch Linux
and CachyOS. The initial serving target is the pinned Qwen3.8 2B Q6_K GGUF and
its tokenizer. It binds an OpenAI-compatible chat endpoint to loopback only.

The normal installation uses the distribution's NVIDIA kernel driver and CUDA
userspace. It does **not** install, unload or replace a kernel driver. The
alternate `nvdriver` path is a separate hardware-bring-up procedure, not an
installer default. During project bring-up and qualification, the device-opening
steps in sections 4–5 run on the approved bare-metal device host named by
[`GPU-HOSTS.md`](GPU-HOSTS.md); this installation guide is not itself
authorization for a device run - the GPU-host policy and the approved window
are.

## 1. Prerequisites

Install the build tools and CUDA toolkit:

```sh
sudo pacman -S --needed base-devel git rustup cuda
rustup default stable
rustup component add rustfmt clippy
```

Install the NVIDIA open-kernel-module package that matches the running kernel
and the NVIDIA userspace. Package names differ by distribution and kernel: for
example, CachyOS uses a kernel-specific package, while other Arch installations
may use `nvidia-open` or `nvidia-open-dkms` with the matching headers. Do not
mix a CachyOS kernel package with an unrelated kernel, and do not install two
competing NVIDIA kernel-module packages.

Check the loaded driver and userspace before building:

```sh
uname -r
modinfo -F version nvidia
nvcc --version
```

A driver/library version mismatch after a package upgrade is not a supported
serving state. Finish the distribution's normal reboot procedure before trying
to run the engine; the installer must not attempt a live driver swap.

For the GA107M laptop target, the measured fixture cell is 4 GiB VRAM and
`sm_86`. That is a cell fact, not a claim that every model fits. The staged
Qwen3.8 implementation accepts a context from 1 through 32,768 tokens (32,768 if you pass none). The longest measured prompt is
[2048 words](qa/2026-12-29-packed-kernel-window.md).
Full-attention K/V is stored per request as Q4_0 blocks (32 values, 4-bit
payloads and FP16 scales) and decoded into bounded FP32 attention workspace;
recurrent state and that transient workspace are not Q4.

## 2. Source and rebuild identity

Use a separate engine checkout and a clean, dedicated driver-source checkout
for the rebuild provenance wrapper:

```sh
git clone https://github.com/TheArchitectit/rustilio-engine.git
cd rustilio-engine

git clone https://github.com/nvdriver/nvdriver.git \
  "$HOME/.local/share/nvdriver-upstream"
export NVDRIVER_SOURCE="$HOME/.local/share/nvdriver-upstream"
```

The driver source is used for identity and build-policy checks here. Cloning it
does not build, install or load its kernel module. The wrapper refreshes the
latest official stable Rust and verifies the canonical live driver source at
run start and again at handoff. It does not establish a frozen driver pin.
Use `python3 -B` for driver tooling as well: the provenance check rejects
matching ignored files, including a `tools/__pycache__/` directory created by
an unguarded Python invocation. Do not reset a checkout or delete an unknown
path to make this check pass; inspect it and use a fresh clean clone when
needed.

Build the CUDA server through the required wrapper:

```sh
python3 -B scripts/rebuild.py -- sh -c '
  cargo build --locked --release --features cuda,local-chat-api &&
  mkdir -p target/release &&
  cp "$CARGO_TARGET_DIR/release/rustilio-engine" target/release/rustilio-engine
'
```

The wrapper uses a unique temporary target directory and removes it after the
run. This command copies the verified executable to
`target/release/rustilio-engine` before that cleanup. Building does not
initialize a GPU.

## 3. Model and tokenizer

Use open GGUF weights only. Set these variables to the locally staged files:

```sh
export RUSTILIO_Q35_MODEL="$HOME/.local/share/rustilio-models/Qwen3.8-2B-Q6_K.gguf"
export RUSTILIO_Q35_TOKENIZER="$HOME/.local/share/rustilio-models/tokenizer.json"
```

The serving command authenticates the model before opening the device. The
expected artifact identities are:

```text
Qwen3.8-2B-Q6_K.gguf
size:    1606323584 bytes
SHA-256: 0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df

tokenizer.json
size:    12809320 bytes
SHA-256: 0997f410c57a1f4e53b09e4be8f4a172d90edd9564368fb0847030937229b9f3
```

Verify staged copies independently:

```sh
stat -c '%n %s bytes' "$RUSTILIO_Q35_MODEL" "$RUSTILIO_Q35_TOKENIZER"
sha256sum "$RUSTILIO_Q35_MODEL" "$RUSTILIO_Q35_TOKENIZER"
```

Do not commit model weights, tokenizer assets or local paths to the repository.

## 4. Stock CUDA preflight

Before any command that opens an NVIDIA device, check kernel health and stop if
there is a new oops or an NVIDIA thread stuck in uninterruptible sleep:

```sh
cat /proc/sys/kernel/tainted
ps -eLo stat,comm | grep -E '^D.*(nv_open_q|nvidia)'
```

An out-of-tree-module taint can be normal for a distribution NVIDIA module; an
oops or stuck device thread is a stop condition. Run each device-opening probe
with its own timeout, in the foreground, and inspect its result before the next
step:

```sh
timeout 15s nvidia-smi
timeout 60s target/release/rustilio-engine check-cuda 0
```

The fixture gate must end in `CUDA parity PASS (atol=0.00001, rtol=0.00001)`.
A fixture PASS does not establish real-model output, serving readiness,
throughput or support for another GPU. A failed fixture stops the serving
attempt; it is never replaced with a generated or alternative fixture.

## 5. Start the real endpoint

Select CUDA explicitly with the final device-index argument:

```sh
target/release/rustilio-engine serve-qwen35 \
  "$RUSTILIO_Q35_MODEL" "$RUSTILIO_Q35_TOKENIZER" \
  8080 1024 0
```

Startup reports `Qwen3.8 KV cache: Q4_0 (32-value blocks, FP16 scales)`.
Wait for this readiness line before sending a request:

```text
Qwen3.8 CUDA chat ready: http://127.0.0.1:8080/v1/chat/completions
```

From another terminal on the same machine:

```sh
curl --fail-with-body --max-time 600 \
  http://127.0.0.1:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{
    "model": "qwen3.8-2b-q6_k",
    "messages": [
      {"role": "system", "content": "You are a concise assistant."},
      {"role": "user", "content": "Reply with exactly: CUDA endpoint ready"}
    ],
    "max_tokens": 16,
    "temperature": 0,
    "stream": false
  }'
```

Acceptance requires an HTTP success response containing generated text in
`choices[0].message.content`. A loaded model, an open port, a fixture PASS or a
successful CPU oracle is not endpoint acceptance. CUDA errors must be returned
as errors; there is no CPU serving mode or silent CPU fallback.

The initial server is loopback-only. Do not expose it on a LAN or public
interface as part of installation.

## 6. Alternate `nvdriver`: separate approval procedure

The clean-room `nvdriver` module is experimental and is not a supported default.
All device work with it runs bare metal on the approved device host under the
GPU-host policy (no container, VM or passthrough guest is a run target; an
earlier VFIO-guest draft is retired) and requires an approved window with
exactly one assigned GPU. Bare-metal driver replacement is outside this
runbook.

Before a hardware window, all of these must be verified:

- IOMMU is enabled (`intel_iommu=on iommu=pt` on Intel), and the GPU's IOMMU
  group contains only that GPU and its eligible same-slot functions. On the
  verified CachyOS cell, `/usr/bin/qemu-system-x86_64` is supplied by the
  `qemu-system-x86` package; no `qemu-full` metapackage is required.
- The hardware watchdog is present and actively petted. `RuntimeWatchdogUSec=0`
  means systemd is not petting it; a separate watchdog daemon or petter must
  then be running with the device held open.
- Independent switched power recovery is available and tested. A watchdog or
  SSH session alone is not a switched PDU.
- Restart alerts are configured and delivered to the named recovery owner.
- The named owner has explicitly opened a window and has recovery authority.
- The driver tree is clean and current, and its required full validation gate
  has passed at the exact run-start identity.
- No process holds the host GPU or its DRM nodes. A display compositor and
  `nvidia-powerd` count as holders; do not unbind a device while they remain.
- Every device-opening command has a short foreground timeout. A timeout is a
  stop signal, not a reason to retry.

The upstream VFIO runner performs device unbinding and does not automatically
restore the stock binding. Do not treat a completed VM run as proof that the
host display stack was restored. Never issue a GPU reset through sysfs or
`setpci`, and never issue a remote reboot, shutdown or poweroff as an
installation step.

A future Arch package or installer must keep this path separate from the stock
installation and fail closed when any prerequisite is absent.

## 7. Installer contract for the follow-up work

The later installer should automate the verified stock path in sections 1–5:

1. Detect Arch/CachyOS, the running kernel, matching headers, NVIDIA kernel and
   userspace versions, CUDA/NVRTC and available disk space.
2. Refuse a version mismatch, missing toolchain, unsupported command or device
   failure instead of patching around it.
3. Install only the requested user-level engine files and explicitly selected
   model assets. Kernel-driver changes require a separate, explicit flow.
4. Preserve the rebuild wrapper and live-source provenance checks; do not invent
   an `nvdriver` commit pin or vendor its source.
5. Verify model size and SHA-256 before use.
6. Require explicit CUDA selection and retain loopback-only serving by default.
7. Print the exact build and run commands, redact machine identity from logs,
   and never claim endpoint readiness before the readiness line and a real HTTP
   generation have succeeded.

Packaging, a systemd unit, unattended upgrades and the alternate-driver flow
are follow-up features, not implemented by this document.
