# P6.1 — Release readiness

**Entry / dependencies:** P0-P4 closed with actual measurements, including the P3 measurement method and the P3.2a resource contract; measured P5 including the same-cell P5.2 primary qualification is mandatory before P6.1, because product inference is GPU-only on open GGUF (D-LI-06 resolved for the GPU requirement); the CPU is a test-phase oracle only, with no CPU product backend, serving or fallback, and RAM/SSD staging is allowed. P6.2 is not required. No download, hardware, driver or service action.
**Owner role:** release engineer for P6.1a; QA engineer for P6.1b. **Separate reviewer role:** independent QA auditor and independent release auditor; a different session, never the writer.
**Effort:** M, 3-5 sessions for P6.1a; M-L, 5-8 sessions for P6.1b.
**Observable pass:** the Qwen4 35B-A3B candidate has pinned identity, a complete manifest, package/control evidence, the measured P5 result including the same-cell P5.2 primary qualification, and every quality, tool, error, sustained-performance and envelope gate passing on the exact declared GPU cell.
**Stop:** any missing measured cell (including a missing or failed P5 or same-cell P5.2 primary), header-only fit/context claim, failed gate or untested control stops the track as `NOT_RUN` with the cell, blocker, owner and expiry named; `BLOCKED` is only the matching workflow status. No partial daily-use claim and no CPU-only claim.
**Rollback:** retain the prior package and ledger; revert candidate selection; no data migration.
**Evidence:** release evidence note for P6.1a; acceptance evidence note for P6.1b, each with labels and command/output paths.

## P6.1a — Release candidate assembly

- **Deliverable:** release manifest for Qwen4 35B-A3B (38.58 GB single GGUF, three hardlinks to one inode, hybrid 8/256 experts, SSM plus attention, embedded nextn) with identity, header coverage, declared context marked as header fact, tensor types vs labels, sidecar coupling, P0-P5 evidence refs and gaps.
- **Deliverable:** evidence ledger built from actual P0-P4 results and the measured P5 result including the same-cell P5.2 primary qualification; missing rows are `NOT_RUN` with an owner.
- **Test:** package the pinned runtime and model, launch offline, select the model, start/stop, read status and logs, force fit/reject, restart, and roll back. Assert the prior package still runs and no other model or backend is substituted.
- **Test:** over-budget configuration is rejected before allocation; a wrong or missing model identity fails closed; no download path exists.

## P6.1b — Daily-use acceptance

- **Test:** fixed prompts and seed at the declared context floor and ceiling; tokens and logits against an independent oracle with a stated tolerance; real EOS, not only a cap stop.
- **Test:** structured tool call parse, argument fidelity and stop token; malformed input, context overflow, missing sidecar and backend failure; no silent CPU fallback.
- **Test:** sustained run with baselines, methodology, cold/warm state and percentiles declared before it; prefill, time to first token and actual decoded-token rate reported.
- **Deliverable:** per-tier memory and I/O bytes from measured counters; an admission check that fails before allocation; a verdict that is `PASS` only when every gate passes.
