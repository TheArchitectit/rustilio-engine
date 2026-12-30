# Pause handoff for the external audit (2026-12-30)

Citation correction (2026-12-30, additive, a SHA-integrity sweep): the `main`
head cited below, `f8bbcecbdfa7f8fc64141a4c84b619b8ec66f145`, is a pre-rewrite
tip that no longer resolves in any clone — it was live when the line was
written — and the `(v0.1.0-alpha.55` parenthetical beside it is wrong: that
tag names `c10964dd422dbb7b6901768af8160c41ca29fa92`. The line itself is kept
verbatim as the state of record at the pause; this note is the correction.
Treat that one citation as NOT_RUN (unverifiable), nothing else in this note.

The owner paused all work for an external audit. All worktrees are clean and
every branch below is pushed; this note is the state of record at the pause.

## Branches and heads

- `main` — `f8bbcecbdfa7f8fc64141a4c84b619b8ec66f145` (v0.1.0-alpha.55,
  the requirement-map repair and the PT-0006 proof-ledger rebuild). No
  in-flight partition is landed.
- `work/2026-12-29-pt-0015-a9ada7a4ab5a` — `84687e54e0718c221ad94efdd63445766b14d989`
  (review ACCEPT; main-first merge head). The lint repair at
  `de2c4b6` is in the branch.
- `work/2026-12-29-pt-0025-6077258af43f` —
  `a61f7920c48e9014bfdca7889cc0a39bf066768f` (review ACCEPT at `b1569dd`;
  main-first merged head).
- `work/2026-12-29-pt-0026-cebc6cc088bb` —
  `b7d857c77ea65fed8b75b5e83b5159e987231ff4` (review ACCEPT at `2238cc4`;
  two performance commits added after that review, not yet re-reviewed).
- `work/2026-12-29-pt-0024-f6370275844f` —
  `ae794c7da28963e81d699fc63e5d0ef0e34f8e75` (review ACCEPT).
- `preview/prefill-pt0025-pt0026` — `3c5d576716a6455a3bd973f1e2f77892782d26c6`
  (PT-0025 + PT-0026 for live testing; this is what the :8080 server runs).

## Server state

The endpoint runs the preview build (PID 2234153) on 8080 with the pinned
Qwen3.8 2B Q6_K pack, context 32768. It is idle. The `inference:` timing line
in `~/battery-logs/server-preview4.log` reports prompt tokens, generated
tokens, prefill ms and total ms for every request.

## What the post-review PT-0026 commits do

The accepted batched-prefill path still launched one CUDA kernel per prompt
position and synchronized per position, so a 70 KiB prompt (8,762 prompt
tokens) took 482 s after the first attempt — the same order as the 537 s
token-at-a-time baseline. The two new commits add batched FP32 and Q6_K
kernels (one launch per weight tile, grid.z selects the position), upload
weights and all position activations once, and synchronize once per tile.
The timing of the new kernel was not captured before the pause.

## Open items for the audit

- New-kernel **parity is unproven**: the PT-0026 parity and scaling tests are
  still `#[ignore]`; no reference comparison has run against the new kernels.
- The post-review PT-0026 performance commits have not been through
  independent review.
- No battery has completed since the requirement-map and test-totals repair;
  PT-0015, PT-0025 and PT-0026 landings are on hold. PT-0015's battery failed
  once on the pre-existing timing flake
  `anthropic_detected_tcp_reset_cannot_complete` under concurrent build load;
  the quiet rerun was stopped.
- PT-0027 (VRAM, RAM and SSD serving tier wiring over the managed open kernel
  driver) is drafted as `/tmp/register_pt0027.py` on the laptop but has not
  been executed; its registration is deliberately held until after the audit.

## Rules in force during the pause

No long synthetic test runs: performance is read from real inference through
the `inference:` log lines on the server. No further git mutation, battery or
registration until the external audit returns.
