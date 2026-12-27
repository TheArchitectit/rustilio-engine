## Why

The engine has bounded prototype slices and a pinned parity inventory, but no release gate anchored to owned models or a measured envelope. The parent `local-inference-2026` change establishes P0 evidence, P1 core, P2 loopback, P3 measurement, P4 efficiency and P5 accelerator qualification. P6 turns those results into a daily-use release and a separately gated expansion portfolio. Existing owned models drive the design; loader support does not.

Qwen4 35B-A3B is the primary daily candidate: a 38.58 GB single GGUF, three hardlinks to one inode, hybrid 8/256 experts, SSM plus attention and embedded nextn, for tool and long-context work. Muse Glimmer 30B (dense, mixed quants, windowed attention) or Inkling-2-Mini (loop/SWA, GGUF plus native) is the contrast second graph. Header evidence is not proof of completeness, fit, sidecar pairing or usable context. No download is assumed.

## What Changes

- Add two capability deltas: `release-readiness` and `expansion-qualification`.
- Release readiness requires P0-P4 actual measurements and measured P5 including the same-cell P5.2 primary qualification before P6.1 (D-LI-06 resolved for the GPU requirement: product inference is GPU-only on open GGUF, the CPU is a test-phase oracle only, with no CPU product backend, serving or fallback, and RAM/SSD staging is allowed), a pinned candidate identity, quality/tool/error gates, sustained performance against declared baselines, packaging and operator controls.
- Expansion qualification proves a distinct second graph in a separate release-envelope rerun on the GPU product path against the independent CPU oracle, with no credit from the P5.2 device-path second graph (O-REV-1), then keeps native, vision embedding parity, speculative verifier-only differential, product surfaces, multi-device and beyond-memory tracks as independent gates.
- Record plan, tasks, traceability and sprint route only; no implementation, model run, hardware, driver or service action.

## Impact

This package adds documentation only under `openspec/changes/product-release/`. It does not change code, configuration, the parent change or any support claim. Every gate here is proposed and unmeasured; no status is inherited from a prototype slice. The calibration candidate is only the exact Qwen3.8 2B Q6_K artifact; a compact Qwen3 is a distinct candidate, not the calibration, and Ling 8.41 GB Q8 (8/128) is a separate MoE isolation test, not a calibration candidate. Flash-Next (~94 GB, 10/512) and DeepSeek (116.84 GB, 6/384) are beyond-memory tests; a partial 2/5 DeepSeek set is rejected. Qwen3.6 35B UD-Q4_K_XL is historical and absent, not required; the actual 27B is a different model. See [the architecture boundary](../../../docs/architecture.md) and [the pinned parity inventory](../../../docs/parity/strata-v0.2.38.md).
