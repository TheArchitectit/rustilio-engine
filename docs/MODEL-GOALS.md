# Model goals and where we are

[Back to the README](../README.md)

RUSTILIO is being built to run models larger than your graphics card on hardware you already have. This page shows which models that means, why they were picked, and how far the engine has got.

*Status as of January 1, 2027. The slice board is generated in the claim ledger, the ref `refs/claims/ledger`; fetch it explicitly (`git fetch origin +refs/claims/ledger:refs/claims/ledger`) and read `BOARD.md`.*

<p align="center">
  <img src="assets/model-ladder.svg" alt="Model ladder: Qwen3.8 2B is on the bench, serving chat through CUDA; strict parity has not passed and the declared engine-parity class judgment is in review. MiniCPM5-15B is the current first model: its graph generates on the device and a served request answers (measured 2027-01-01). Qwen4-35B-A3B remains the target and does not run yet." width="100%">
</p>

## The target: Qwen4-35B-A3B

A sparse mixture-of-experts model that mixes attention with recurrent state-space blocks: 41 blocks, 256 experts with 8 active per token. It is the first daily-primary candidate, for tool use and long context, and it is phase 2 of the plan: it starts once the engine works end to end on a small model. It puts real pressure on the part we care most about, which is deciding where model data lives.

<p align="center">
  <img src="assets/memory-budget.svg" alt="The 38.58 GB Qwen4 file holds 21.34 GB of expert tensors, a 14.08 GB per-layer embedding table and about 3.16 GB of everything else. A 16 GiB card holds 17.18 GB." width="100%">
</p>

- **The experts** are picked by routing, a few per token, so the order they sit in the file is not the order they are needed.
- **The embedding table** is read one 88-byte row at a time, while memory moves in 4 KiB pages. It should never be loaded whole just because one row was asked for.
- **Everything else** is what is left of the file after those two (a subtraction, not a measured GPU budget).

## Today against the goal

| What the goal needs | Where it stands | State |
| --- | --- | --- |
| Know exactly which model file is loaded | Checked artifact identity and admission, accepted after review ([SL-0005](review-2026/audit/p11-2026-12-28.md)) | **Tested** on synthetic fixtures |
| Read packed weights safely, row by row | Checked descriptors accepted ([PT-0009](../openspec/changes/product-efficiency/reviews/p41a-packed-descriptors.md)) | **Tested** on synthetic fixtures, not a real pack |
| Compute on quantized weights | Packed operators and bounded scratch accepted ([PT-0010](../openspec/changes/product-efficiency/reviews/p41b-packed-operators.md)) | **Tested** on CPU; the Q6_K x Q8_K kernel also runs on the card for the Qwen3.8 pack |
| Run a real model on the GPU | Chat served for Qwen3.8 2B Q6_K. Matrix-vector products run on the card, other operators on the CPU | **Serving** on one laptop cell |
| Prove the GPU output is right and measure speed | Fixture kernels match the CPU reference. Wall-clock time is [measured](qa/2026-12-29-packed-kernel-window.md) on one cell. The [model-level comparison](../openspec/changes/product-core/evidence/p12b/00-summary.md) failed at all 36 compared positions, with the same top token | **Not passing** |
| Place data across GPU, RAM and SSD | A bounded RAM read cache is in the serving path; the SSD tier and the full planner are not | **First tier** |
| Run Qwen4-35B-A3B | The release the earlier rows lead to | **Planned** |

## The bring-up path

Engine first, then models. This is the order in the [phased model record](../openspec/changes/product-evidence/decisions.md#9-owner-record-d-li-02-phased-model-order-2026-12-28) of December 28.

1. **Phase 1, active: small models.** Qwen3.8 2B Q6_K is the serving baseline, 1.61 GB on disk, and it worked the operators, state, serving and qualification paths end to end.
2. **Current model order (owner, 2027-01-01): MiniCPM5-15B-A2.5B first,** then the Qwen3.8 2B serving baseline, then Inkling-2-Mini. MiniCPM5 leads because its routed-expert layer already matches an independent reference on CPU and its active footprint is the smallest of the next candidates; the [register](MODEL-CANDIDATES.md#ordering-decision-2027-01-01-supersedes-the-model-order-above) carries the dated record.
3. **Then more models, one at a time,** each added as its support is built and qualified, on the same runtime and gates.
4. **Phase 2: Qwen4-35B-A3B,** the first daily-primary candidate for the measured GPU release.
5. **Later: a second graph,** Muse 1.5 30B or Inkling-2-Mini. Neither is selected or started beyond its place in the order above.

## Tiny MoE candidates

A small model with many experts exercises routing and expert streaming without a huge download. Two are [on file](MODEL-CANDIDATES.md). Bienenelfe-Mini is Apache 2.0; this project is research, any internal use is for research, and all use of the model is subject to the end user's licence agreement with the model's creator. MiniCPM5 has gone further: the pinned file is bound and one layer's routed-expert transform [matches an independent reference on CPU](../openspec/changes/minicpm5-packed-moe/evidence/pt0022-real-ranges.md). The CPU test graph generates tokens. PT-0024 was accepted in the ledger, but that event does not prove independent full-graph parity or device serving. See the [current scope](../openspec/changes/minicpm5-packed-moe/findings.md).

| | **Bienenelfe-Mini** (research only) | **MiniCPM5-15B-A2.5B** (current priority) |
| --- | --- | --- |
| Publisher | Aleph Alpha | OpenBMB |
| Total / active parameters | 11.9B / 0.65B | 15B / 2.5B |
| Experts per token | 6 of 384, plus 1 shared | 16 of 160, plus 1 shared |
| Context (publisher figure) | 262K | 524K |
| GGUF sizes | 5.37 to 10.8 GB | 9.12 to 30 GB |
| Why it is interesting | 50 layers, all MoE: a hard routing test that is cheap to compute | A published 862 MB drafter for early speculative decoding |
| License | Apache 2.0; all use is subject to the end user's licence agreement with the model's creator | Apache 2.0 |
| Sources | [model card](https://huggingface.co/Aleph-Alpha/Bienenelfe-Mini), [GGUF](https://huggingface.co/Aleph-Alpha/Bienenelfe-Mini-GGUF) | [model card](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B), [GGUF](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B-GGUF), [drafter](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B-DSpark-GGUF) |

Bienenelfe-Mini is not authorized as a next model; adding one is an owner decision. Before trusting a MiniCPM5 conversion as a reference, check it: [Atomic Chat reports](https://huggingface.co/AtomicChat/MiniCPM5-15B-A2.5B) that its own BF16 GGUF matched the native checkpoint at 387 of 589 positions.

<p align="center">
  <img src="assets/model-sizes.svg" alt="File size against card memory: Qwen3.8 2B 1.61 GB, Bienenelfe-Mini about 8 GB, MiniCPM5-15B 9.12 GB, Qwen4 38.58 GB, with 4 GiB and 16 GiB marked. File size only, not a fit claim." width="100%">
</p>

## Help get there

Pick up a [slice](../README.md#build-with-us-humans-and-agents), or [sponsor the work](../README.md#sponsor).
