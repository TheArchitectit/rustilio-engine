# CUDA device parity on build-host — first real execution

**Date:** 2026-12-24
**Source:** `research/alternate-driver-support` at `a669997e38c5da746ed969f322f409cfe17b9a5a` (rebased onto main `1ca0548a42cb8e37f30d71d1c3a0c0219dda302a`)
**Host:** build-host, Ubuntu 26.04.1, NVIDIA GeForce RTX 4080 SUPER 16 GB, `sm_89`
**Driver:** proprietary (`proc_version`), NVRTC 12 present
**Binary:** release build with `--features cuda`, built in the pinned Rust 1.100.1
runner image and copied to the host

## Procedure

The daily driver `strata-qwen4-unc-ad-q4km.service` held ~15.7 GB VRAM. It was
stopped only for the parity run, with a restart trap, and restarted immediately.

```sh
sudo systemctl stop strata-qwen4-unc-ad-q4km.service
LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu /tmp/rustilio-engine check-cuda 0
```

## Result

`check_cuda_rc=0`, final line `CUDA parity PASS (atol=0.00001, rtol=0.00001)`.

Every reported delta was exactly `0.00000000e0`:

- 257x17 FP32 matvec and three resident rounds
- five resident activation-width/interleaving cases
- all prepared fixtures: logits and generation
- contextual prompts `[1,0]` -> `[2]` and `[2,0]` -> `[1]`

## What this proves

Real driver JIT, device launch, numerical parity and fixture token/stop parity
on an Ada RTX 4080 SUPER. This closes the "no device execution" gap for the
CUDA fixture path.

## What it does not prove

No Qwen, Glimmer or SmolLM2 CUDA model path; no quantized kernels; no
multi-device, throughput, memory or sustained-run claim; no other driver/OS/GPU.
The binary was built in a container but executed directly on the host.

## Restart

The systemd trap restarted `strata-qwen4-unc-ad-q4km.service`; it reports
active. The model reload takes time, so the :8090 listener and VRAM use return
after load.
