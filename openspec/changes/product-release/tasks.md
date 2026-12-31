# Execution plan — product release

This is the P6 work queue under `local-inference-2026`. No box starts checked. A task is complete only with the named evidence; a plan document is not a result.

## P6.1a — Release candidate assembly

- [ ] 1.1 Pin the Qwen4 35B-A3B candidate: 38.58 GB single GGUF, three hardlinks to one inode, device/inode/length/whole-file hash, header coverage, hybrid 8/256 experts, SSM plus attention and embedded nextn. Record declared context and tensor types as header facts, not usable-context or fit proof.
- [ ] 1.2 Assemble the release manifest and evidence ledger from P0-P4 actual measurements and the measured P5 result including the same-cell P5.2 primary qualification, which is mandatory before P6.1 because product inference is GPU-only on open GGUF (D-LI-06 resolved for the GPU requirement; no CPU product backend, serving or fallback; the CPU is a test-phase oracle only; RAM/SSD staging is allowed). Mark every missing cell `NOT_RUN` with an owner.
- [ ] 1.3 Package and test the operator surface: pinned runtime and model identity, offline launch, selection, start/stop, status, fit/reject, logs, restart and rollback. Reject over-budget configurations before allocation.
- [ ] 1.4 Write the release evidence note with evidence labels, exact commands and output paths. Do not record a signoff.

## P6.1b — Daily-use acceptance

- [ ] 2.1 Quality gate: fixed prompts and seed at the declared context floor and ceiling, tokens/logits against an independent oracle, real EOS, stated tolerance.
- [ ] 2.2 Tool and error gate: structured call parse, argument fidelity and stop token; malformed input, context overflow, missing sidecar and backend failure fail closed with no CPU substitution or CPU product fallback.
- [ ] 2.3 Sustained performance: declare baselines, methodology, cold/warm state and percentiles before the run; report prefill, time to first token and actual decoded-token rate over a sustained run.
- [ ] 2.4 Envelope and verdict: derive per-tier bytes from measured counters, fail before allocation when over budget, and mark `PASS` only if every gate passes; otherwise record `NOT_RUN` with the named cell, blocker, owner and expiry.

## P6.2a — Release-envelope second-graph qualification (GPU rerun against the CPU oracle)

- [ ] 3.1 Select one second graph: Muse Glimmer 30B dense mixed quants or Inkling-2-Mini loop/SWA GGUF or native. Record identity and header coverage; pair no sidecar by filename, directory or proximity.
- [ ] 3.2 Run the graph through the same request, operator and backend contracts in a separate release-envelope rerun on the GPU product path compared against the independent CPU oracle; no forked generation loop. This P6.2a rerun consumes no P5.2 device-path second-graph evidence as credit, and none crosses back (O-REV-1).
- [ ] 3.3 Run quality, tool and error cases at the declared context floor and ceiling with real EOS, and apply the same resource algebra and sustained-performance method.
- [ ] 3.4 Record a per-graph verdict. A pass does not transfer to another family or container.

## P6.2b — Expansion qualification registry

- [ ] 4.1 Native container gate: index/shard identity and parity for the chosen native pack; a GGUF pass cannot satisfy it.
- [ ] 4.2 Vision embedding parity gate: projector embeddings and tokens against the reference, a separate projector budget, and refusal for a partial tower.
- [ ] 4.3 Speculative verifier-only differential gate: target output and tool events unchanged with the drafter attached; acceptance is not quality; sidecars only when header-coupled.
- [ ] 4.4 Wider backlog and beyond-memory registry: product surfaces, multi-device, Flash-Next (~94 GB, 10/512) and DeepSeek (116.84 GB, 6/384) are separate admission tests; reject the partial 2/5 DeepSeek set; no download.
- [ ] 4.5 Maintain the qualification ledger with one row per track; every unobserved track stays `NOT_RUN` with an owner and no bundled or inherited claim.

## 5. Installer and managed service (row product-release-08)

- [ ] 5.1 Write the installer: versioned prefix, user-path link, configuration file, and an idempotent re-run.
- [ ] 5.2 Write the user service unit with a fixed port, a stale-process guard, configuration checks and journald logging.
- [ ] 5.3 Prove install, start, stop, restart, upgrade and missing-configuration refusal on a clean host account, and record the commands and results.

## P6.2f — Loopback settings surface (row product-release-09)

- [ ] 6.1 Add a typed settings document and store with atomic replacement, provenance and validation tests.
- [ ] 6.2 Serve the loopback web page and JSON API with a strict Host/Origin guard, a content-security policy and route tests.
- [ ] 6.3 Wire the surface into the installer, settings file and docs, and prove restart apply and explicit-value preservation.
- [ ] 6.4 Record the settings-surface evidence and update the README; no device qualification is claimed.
