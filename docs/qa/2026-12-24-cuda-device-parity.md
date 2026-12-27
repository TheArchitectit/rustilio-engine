# CUDA device parity — first real execution

**Date:** 2026-12-24
**Source:** `research/alternate-driver-support` branch snapshot (rebased onto the then-main line); the exact revisions are recorded in the local infra-info drop, not reproduced here
**Cell:** one Ada-generation 16 GiB card, `sm_89`
**Driver:** proprietary (`proc_version`), NVRTC 12 present
**Binary:** release build with `--features cuda`, built in the pinned Rust 1.100.1
runner image and copied to the host

> Sanitized tracked record. Host identity and full raw output live in the local
> infra-info drop (gitignored). The device portion was recorded outside the
> project's device envelope (bare-metal desktop) — retained as labelled history
> only; it supports no envelope-gated claim (no waiver exists).

## Procedure

A resident model service held about 15.7 GB of VRAM on the same card. It was
stopped only for the parity run, with a restart trap, and restarted immediately.
The release binary was invoked as `check-cuda 0` with `LD_LIBRARY_PATH` pinned to
the toolkit-12 library directory.

## Result

`check_cuda_rc=0`, final line `CUDA parity PASS (atol=0.00001, rtol=0.00001)`.

Every reported delta was exactly `0.00000000e0`:

- 257x17 FP32 matvec and three resident rounds
- five resident activation-width/interleaving cases
- all prepared fixtures: logits and generation
- contextual prompts `[1,0]` -> `[2]` and `[2,0]` -> `[1]`

## What this records

A real driver JIT, device launch, and fixture numeric/token/stop comparison were
observed on a single Ada-generation 16 GiB card. As history this documents the
first execution of the CUDA fixture path; as an out-of-envelope record it closes
nothing acceptance-gated, is cited as neither parity nor acceptance evidence, and
the "no device execution" gap for accepted evidence stands until an approved
in-envelope cell runs.

## What it does not prove

No Qwen, Glimmer or SmolLM2 CUDA model path; no quantized kernels; no
multi-device, throughput, memory or sustained-run claim; no other driver, OS or
GPU. The binary was built in a container but executed directly on a bare-metal
desktop host. As an out-of-envelope record it supports no envelope-gated claim.

## Restart

The service's restart trap brought the resident model back; it reports active.
The model reload takes time, so the listener and VRAM use return after load.
