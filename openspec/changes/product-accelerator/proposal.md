# Product accelerator (P5) — proposal

## Why

RUSTILIO has one measured accelerator path (stock Ada `sm_89` JIT, launch and fixture parity) but no owned model on a device, no reusable device-identity cell, no interchangeable backend, no measured transfer and no multi-device plan. Alternate-driver research is a separate blocked hold and proves nothing about model acceleration. This change defines a qualified accelerator cell so "accelerator" is evidence, not a claim.
## What Changes

- `device-qualification`: stock GPU first after recorded safety approval, device and environment identity, and the alternate kernel driver as an independent hold.
- `accelerated-inference`: one interchangeable backend contract with explicit selection, real-model parity before any claim, measured transfer per cell, and an explicit multi-device split plan with rollback.
- Design drivers from metadata candidates only: Qwen4 35B-A3B (38.58 GB single GGUF, three hardlinks, hybrid 8/256 experts, SSM+attention, embedded nextn) primary; the exact Qwen3.8 2B Q6_K artifact as calibration (not any small Qwen3); Muse Glimmer 30B dense mixed quants or Inkling-2-Mini loop/SWA as the second graph, qualified only in P5.2; Ling 8.41 GB Q8 as a separate MoE isolation test (not beyond memory); Flash-Next ~94 GB (10/512) and DeepSeek 116.84 GB (6/384) as separate beyond-memory admission tests, with DeepSeek requiring an engram manifest.
- Nine files: this proposal, design, tasks, traceability, sprint plan, two capability deltas and two sprint briefs.
## Impact

Documentation and specification only: no implementation, dependency, model read or run, download, driver install, service change or device step. Local serving is in scope; cross-model routing, cascades and agent orchestration are not. Only the P5.1a stock fixture is independent after P0 and D-LI-05 on a separately approved host; a missing or nonpassing fixture always stops. P5.1b requires a current same-cell P5.1a PASS, P1.1 verified artifact identity, a P1.2 CPU reference for that calibration graph, P3.2a admission and a minimal packed device operator path (P4.1 plus the calibration backend brought up in P5.1b, not depending on P5.2); P5.2 adds general backend coverage, transfer, split plan and the primary model. A gate result is only PASS, FAIL or NOT_RUN; BLOCKED is workflow status and maps to NOT_RUN with blocker, owner and expiry. Header metadata is a candidate, not proof of completeness, fit, pairing or usable context. No support claim; the alternate driver stays HOLD; LLMs and live model runs stay off.
