# Tasks — product accelerator

Rows TK-0124..TK-0128 are the P5.2b batched-prefill rows, the second `## P5.2b` section below; they are keyed in `openspec/slices/task-map.jsonl` as `section: "4"` with `task: "4.1".."4.5"`, and exactly those numbers are also carried by the split-plan rows TK-0076..TK-0078 (`section: "P5.2"`, `task: "4.1".."4.3"`) in the first `## P5.2b` section, so cite these rows by TK id and never by number. The batched-prefill rows have executed in part: the implementation and the parity, control and guard runs are recorded in `openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md`, while the TK-0124 profiling baseline and the TK-0127 served measurement remain unrun. Every box below stays unchecked: only the independent post-commit audit ticks a task box, and this list is not that audit.

## P5.1a — qualification cell on an approved stock host

- [ ] 1.1 Record the approved host, window, power-cycle authority, watchdog, restart alert and the single-GPU VFIO-only disposable-guest envelope as the safety approval.
- [ ] 1.2 Record ordinal, name, compute capability, UUID/PCI, driver version and kind, runtime and toolkit/NVRTC.
- [ ] 1.3 Pin the revision, exact commands, exit statuses and whether device execution occurred.
- [ ] 1.4 Reproduce the stock fixture gate and record PASS; a missing or nonpassing fixture is FAIL or NOT_RUN with a named blocker, owner and expiry and always stops — no model step follows.
- [ ] 1.5 Write the cell note under `docs/qa/` with inspected/measured/inferred/NOT_RUN labels.

## P5.1b — real-model stock-device qualification

- [ ] 2.1 Declare the primary metadata candidate (Qwen4 35B-A3B, 38.58 GB, three hardlinks, 8/256 experts, SSM+attention, embedded nextn) as a candidate only.
- [ ] 2.2 Declare the exact Qwen3.8 2B Q6_K calibration artifact (not a generic small Qwen3); the second graph is not declared here.
- [ ] 2.3 Confirm prerequisites: current same-cell P5.1a PASS, P1.1 verified artifact identity, P3.2a admission, and P4.1 packed operators with the calibration backend brought up in P5.1b (not depending on P5.2).
- [ ] 2.4 Record the P1.2 CPU-reference tokens and logits for the calibration graph on a pinned input.
- [ ] 2.5 Reproduce the calibration model on the stock device and require exact deterministic same-artifact token streams, stops, EOS and finite teacher-forced logits inside the tolerance declared before the run; any mismatch is FAIL.
- [ ] 2.6 Record fit and usable context from measured allocation; keep the primary model BEHAVIOR-PENDING until a whole-file device run exists.

## P5.2a — explicitly selected backend, parity and transfer

- [ ] 3.1 Specify the backend contract, explicit selection and identity report.
- [ ] 3.2 Prove a CPU-only build rejects an accelerator request without substitution (off-device).
- [ ] 3.3 Prove failure paths with injected seams; never trigger a negative test on a device.
- [ ] 3.4 Gate real-model parity for the primary model (the calibration model was gated in P5.1b); this same-cell P5.2 primary qualification is mandatory before P6.1 (D-LI-06 resolved). The second graph is gated separately in 3.5.
- [ ] 3.5 Gate the device-path second-graph qualification on the same runtime and record it separately; P6.2a is a separate release-envelope rerun on the GPU product path against the independent CPU oracle, and neither cross-credits (O-REV-1).
- [ ] 3.6 Measure host-to-device and device-to-host transfer per cell: bytes, counts, bandwidth, variance.

## P5.2b — split plan and rollback (split-plan rows TK-0076..TK-0078, numbered 4.1-4.3)

- [ ] 4.1 Write the split plan: placement, peer-access assumptions, failure handling and a single-device rollback (the CPU oracle is the test-phase reference of record, never a product fallback).
- [ ] 4.2 Record the split NOT_RUN with a named blocker, owner and expiry until single-device evidence exists.
- [ ] 4.3 Keep the alternate kernel driver a separately approved track whose current same-cell PASS is required by every P5 qualification in addition to the stock controls (never replacing them), and keep the ~94 GB / 116.84 GB packs separate 2/5 admission rejects, not cells or P5 tasks; DeepSeek 116.84 GB requires an engram manifest and Ling 8.41 GB is a MoE isolation test, not beyond memory.

## P5.2b — batched prefill for the served dense graph (batched-prefill rows TK-0124..TK-0128)

- [ ] Profile the current serve-qwen35 prefill: per-token CPU/GPU split, weight traffic and kernel launches; record baseline first-token latency at 0.5k, 1k and 2k prompt tokens.
- [ ] Add a batched prefill path to the packed Qwen3.8 session that evaluates prompt positions in batched passes, keeping the token-at-a-time path as the parity reference.
- [ ] Prove parity on a pinned prompt: identical greedy token stream, stops, EOS and finite teacher-forced logits within the tolerance declared before the run.
- [ ] Wire serve-qwen35 to the batched path; measure first-token latency at the same prompt lengths and record the before/after scaling.
- [ ] Record evidence rows and open gaps; no decode-throughput or output-quality claim beyond the measurements.

## P5.2c — batched-prefill device-kernel follow-up (rows TK-0129..TK-0131)

- [ ] 5.1 Read file-backed Q6_K projections in full tiles bounded by the row-element limit; keep the per-row path as the parity reference and record the tile read counts.
- [ ] 5.2 Re-cut and land the CUDA scratch pooling and the on-device Q8_K activation quantization against the ordered-reduction kernel, with the determinism control green and every device test still ignored off-device.
- [ ] 5.3 Record evidence rows and open gaps for the kernel follow-up; no device measurement or speed claim is made without the device window.

## P5.2d — Served prefill is measurable with counters and a reference arm (row product-accelerator-20)

- [ ] 9.1 Land opt-in profiling counters for device calls and bytes, off by default.
- [ ] 9.2 Land the served reference arm behind its feature, refused on any value other than the two named arms.

## P5.3 — Bienenelfe layout (row product-accelerator-21)

- [ ] 10.1 Read the bienenelfe1 header and pin its layout facts; refuse any mismatch before tensor reads.
- [ ] 10.2 Decode one layer with mixed quantization types, per-head query and key normalization and the second post-FFN normalization against a CPU reference.
- [ ] 10.3 Route each token to six of 384 experts plus the shared expert with the unnormalized router.
- [ ] 10.4 Add the sliding window with periodic full attention and separate cache segments.
- [ ] 10.5 Run the pinned layout on the device and record parity against the CPU reference; no speed claim.

## P5.2e — Laptop performance loop (row product-accelerator-22)

- [ ] 16.1 Profile the served path with counters on the laptop cell and record separate prefill and decode baselines with bottleneck evidence.
- [ ] 16.2 Apply one measured optimization at a time, keeping only changes that improve the same-cell measurement with the correctness suites passing.
- [ ] 16.3 Record the final before/after numbers and remaining gaps; no qualification or competitor claim.


## P5.2f — Engine-parity class for the calibration rows (row product-accelerator-23)

- [ ] 17.1 Split the calibration row: keep the exact-F32 comparison as its own stricter row under the predeclared pair and add the quantized-operator row under the measured engine-parity class bound with the equal-token and equal-argmax condition.
- [ ] 17.2 Record the toolchain and libm identity that produced each oracle digest beside it, so a host that did not produce it reports the anchor as not run rather than a pass or a model failure.
- [ ] 17.3 Run both rows on one supervised cell with the pinned artifact and record the numbers, the cell, the artifact and the anchor identities; close the model-workload finding only if both rows pass.
