# Design

One Rust request engine, with family adapters and shared backend contracts. Distinguish compatibility behavior, on-device correctness and performance. Maintain a pinned model and package inventory with source, build, OS, hardware, driver and evidence IDs. Track unreproduced or unsupported reference cells separately from failing target cases. No rebase of acceptance from upstream main without a reviewed delta.

Risks: orphaned feed assets (verify actual acquisition before delivery acceptance), stale matrices (triangulate docs, release, selectors and actual reference), scope creep (reuse per-family operators before serving), GPU resource overcommit (require approved spare target), memory/quant tradeoffs (measure before defaults), license constraints (review each model and package; no redistributed weights by default). RedEye is the future trace review lane, DevGate the promotion gate. Until wired, do not infer central acceptance from local runs.
